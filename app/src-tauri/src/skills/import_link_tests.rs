// 깃허브 링크 가져오기 시험(import_link.rs 의 `mod tests`, 받기는 가짜 클로저 — 실제 네트워크 0회):
// T15.10 형식 밖 링크는 받기 전에 E_SKILL_LINK · 링크 조각이 받기 인자로 · 받기 실패 코드 그대로 ·
// 받은 바이트는 붙여넣기와 같은 검사(크기·앞머리) · 같은 이름 `exists` → 글 다시 보내 덮어쓰기.
use std::cell::Cell;
use std::fs;
use std::path::PathBuf;

use popeditor_core::limits;
use serde_json::{json, Value};

use super::*;

const LINK: &str = "https://github.com/acme/skills/tree/main/pack/brand-tone";
const MD: &str = "---\nname: brand-tone\ndescription: d\n---\nBody line\n";

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-skill-import-link-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    fn store(&self) -> SkillStore {
        SkillStore::new(&self.0)
    }

    fn skills_dir(&self) -> PathBuf {
        self.0.join("skills")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn returns(bytes: &[u8]) -> impl FnOnce(&str, &str, &str, &str) -> Result<Vec<u8>, AppError> {
    let bytes = bytes.to_vec();
    move |_: &str, _: &str, _: &str, _: &str| Ok(bytes)
}

fn shape(r: &ImportResult) -> Value {
    serde_json::to_value(r).expect("serialize")
}

#[test]
fn t15_10_bad_link_is_refused_before_fetch() {
    let t = TempDir::new("bad-link");
    let calls = Cell::new(0);
    let fetch = |_: &str, _: &str, _: &str, _: &str| {
        calls.set(calls.get() + 1);
        Ok(MD.as_bytes().to_vec())
    };
    let bad = AppError::new(ErrorCode::SkillLink, &[]);
    for link in [
        "https://github.com/acme/skills",
        "http://github.com/acme/skills/tree/main/brand-tone",
        "https://github.com/acme/skills/tree/main/brand-tone?x=1",
        "https://github.com/acme/skills/tree/main/%2e%2e",
        "",
    ] {
        assert_eq!(
            import_link(&t.store(), link, false, fetch),
            Err(bad.clone())
        );
    }
    assert_eq!(calls.get(), 0);
    assert!(!t.skills_dir().exists());
}

#[test]
fn t15_10_link_padded_past_limit_is_refused_before_trim() {
    let t = TempDir::new("padded-link");
    let calls = Cell::new(0);
    let fetch = |_: &str, _: &str, _: &str, _: &str| {
        calls.set(calls.get() + 1);
        Ok(MD.as_bytes().to_vec())
    };
    let padded = format!("{}{LINK}", " ".repeat(limits::get().link_url_max_bytes));
    assert_eq!(
        import_link(&t.store(), &padded, false, fetch),
        Err(AppError::new(ErrorCode::SkillLink, &[]))
    );
    assert_eq!(calls.get(), 0);
    assert!(!t.skills_dir().exists());
}

#[test]
fn t15_10_link_parts_reach_fetch_and_skill_is_saved() {
    let t = TempDir::new("saved");
    let got = Cell::new(None);
    let fetch = |owner: &str, repo: &str, branch: &str, folder: &str| {
        got.set(Some([owner, repo, branch, folder].map(str::to_owned)));
        Ok(MD.as_bytes().to_vec())
    };
    let r = import_link(&t.store(), &format!("  {LINK}/ "), false, fetch).expect("import");
    assert_eq!(
        got.take(),
        Some(["acme", "skills", "main", "pack/brand-tone"].map(str::to_owned))
    );
    let v = shape(&r);
    assert_eq!(v["status"], "saved");
    assert_eq!(v["name"], "brand-tone");
    assert_eq!(
        (v["skipped"].clone(), v["fixed"].clone()),
        (json!(0), json!(false))
    );
    assert_eq!(v["row"]["name"], "brand-tone");
    assert!(v.get("text").is_none());
    let saved = fs::read_to_string(t.skills_dir().join("brand-tone/SKILL.md")).expect("saved");
    assert!(saved.ends_with("Body line\n"));
}

#[test]
fn t15_10_fetch_failure_code_passes_through_unchanged() {
    let t = TempDir::new("fetch-fail");
    for code in [
        ErrorCode::SkillNotFound,
        ErrorCode::SkillDownload,
        ErrorCode::SkillLink,
    ] {
        let fail = AppError::new(code, &[]);
        let fetch = |_: &str, _: &str, _: &str, _: &str| Err(fail.clone().with_cause("fake"));
        assert_eq!(import_link(&t.store(), LINK, false, fetch), Err(fail));
    }
    let size = AppError::new(ErrorCode::FileSize, &[("file", "SKILL.md"), ("limit", "1")]);
    let fetch = |_: &str, _: &str, _: &str, _: &str| Err(size.clone());
    assert_eq!(import_link(&t.store(), LINK, false, fetch), Err(size));
    assert!(!t.skills_dir().exists());
}

#[test]
fn t15_10_fetched_bytes_get_paste_checks() {
    let t = TempDir::new("paste-checks");
    let max = limits::get().skill_paste_max_bytes;
    let size = AppError::new(ErrorCode::FileSize, &[("file", "SKILL.md"), ("limit", "2")]);
    let big = vec![b'a'; max + 1];
    assert_eq!(
        import_link(&t.store(), LINK, false, returns(&big)),
        Err(size)
    );
    let broken = AppError::new(ErrorCode::FileBroken, &[("file", "SKILL.md")]);
    for bytes in [&b"no front matter\n"[..], b"---\nname: x\n---\n\xff\xfe\n"] {
        assert_eq!(
            import_link(&t.store(), LINK, false, returns(bytes)),
            Err(broken.clone())
        );
    }
    assert!(!t.skills_dir().exists());
}

#[test]
fn t15_10_same_name_is_exists_then_text_resend_overwrites() {
    let t = TempDir::new("exists");
    let s = t.store();
    import_link(&s, LINK, false, returns(MD.as_bytes())).expect("first import");
    let newer = MD.replace("Body line", "Newer body");
    let r = import_link(&s, LINK, false, returns(newer.as_bytes())).expect("second import");
    let v = shape(&r);
    assert_eq!(v["status"], "exists");
    assert!(v.get("row").is_none());
    let text = v["text"].as_str().expect("text").to_owned();
    assert!(text.contains("Newer body"));
    let file = t.skills_dir().join("brand-tone/SKILL.md");
    assert!(fs::read_to_string(&file)
        .expect("kept")
        .contains("Body line"));
    let again: ImportResult = import::import_text(&s, text.as_bytes(), true)
        .expect("resend")
        .into();
    assert_eq!(shape(&again)["status"], "saved");
    assert!(fs::read_to_string(&file)
        .expect("replaced")
        .contains("Newer body"));
}
