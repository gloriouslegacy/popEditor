// 가져오기·내보내기 명령 안쪽 함수 시험(import_commands.rs 의 `mod tests`, 대화상자는 고른 결과를 주입):
// T15.1 폴더·zip·붙여넣기 경로(취소 null·zip 크기 먼저·raw 본문 2MB·헤더) · T15.3 같은 이름 `exists` → 글 다시 보내 덮어쓰기 ·
// T15.9 zip 내보내기 왕복(모르는 앞머리 칸 보존)·기본 스킬 내보내기(화면 언어 제목·설명) · 반환 camelCase 모양.
use std::cell::Cell;
use std::fs;

use serde_json::json;

use super::*;
use crate::skills::frontmatter::split;

const MD: &str = "---\nname: brand-tone\ndescription: d\nlicense: MIT\n---\nBody line\n";

/// 테스트마다 다른 폴더(가져올 것 `src` + 데이터 폴더 `data`, 끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-skill-import-cmds-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(dir.join("src")).expect("create test dir");
        Self(dir)
    }

    fn store(&self) -> SkillStore {
        SkillStore::new(&self.0.join("data"))
    }

    fn src(&self, rel: &str) -> PathBuf {
        self.0.join("src").join(rel)
    }

    fn put(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.src(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(&path, bytes).expect("write");
        path
    }

    fn saved(&self, name: &str) -> String {
        let file = self.0.join("data/skills").join(name).join(SKILL_FILE);
        fs::read_to_string(file).expect("saved SKILL.md")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn import_md(s: &SkillStore, text: &str, overwrite: bool) -> ImportResult {
    import::import_text(s, text.as_bytes(), overwrite)
        .expect("import text")
        .into()
}

fn unzip(path: &Path) -> String {
    let found = zip_io::read_zip(&fs::read(path).expect("zip file")).expect("read zip");
    String::from_utf8(found.skill_md).expect("utf-8")
}

#[test]
fn t15_1_cancelled_pick_is_null_and_saves_nothing() {
    let t = TempDir::new("cancel");
    let s = t.store();
    assert_eq!(import_folder(&s, None, false), Ok(None));
    assert_eq!(import_zip(&s, None, false), Ok(None));
    assert_eq!(export(&s, "copy-polish", Lang::Ko, |_| Ok(None)), Ok(None));
    assert!(!t.0.join("data/skills").exists());
}

#[test]
fn t15_1_folder_import_saves_skill_md_and_counts_other_files() {
    let t = TempDir::new("folder");
    t.put("pick/SKILL.md", MD.as_bytes());
    t.put("pick/ref.md", b"r");
    t.put("pick/scripts/run.sh", b"echo");
    let got = import_folder(&t.store(), Some(t.src("pick")), false)
        .unwrap()
        .unwrap();
    let value = serde_json::to_value(&got).unwrap();
    assert_eq!(value["status"], "saved");
    assert_eq!(value["name"], "brand-tone");
    assert_eq!(value["skipped"], 2);
    assert_eq!(value["row"]["bodyBytes"], 10);
    assert!(value.get("text").is_none());
    assert!(t.saved("brand-tone").contains("license: MIT\n"));
    let saved_dir = t.0.join("data/skills/brand-tone");
    assert_eq!(fs::read_dir(saved_dir).unwrap().count(), 1);
}

#[test]
fn t15_1_zip_import_reads_picked_file() {
    let t = TempDir::new("zip");
    let zip = t.put(
        "a.zip",
        &zip_io::write_zip("brand-tone", MD.as_bytes()).unwrap(),
    );
    let got = import_zip(&t.store(), Some(zip), false).unwrap().unwrap();
    assert_eq!(
        (got.status, got.name.as_str(), got.skipped),
        ("saved", "brand-tone", 0)
    );
}

#[test]
fn t15_1_zip_size_is_checked_before_reading_and_folders_are_refused() {
    let t = TempDir::new("zip-size");
    let big = t.src("big.zip");
    let max = limits::get().skill_zip_max_bytes;
    fs::File::create(&big)
        .and_then(|f| f.set_len(max as u64 + 1))
        .expect("sparse zip");
    let size = AppError::new(ErrorCode::FileSize, &[("file", "zip"), ("limit", "50")]);
    assert_eq!(import_zip(&t.store(), Some(big), false), Err(size));
    fs::create_dir_all(t.src("dir.zip")).expect("dir");
    let broken = AppError::new(ErrorCode::FileBroken, &[("file", "zip")]);
    assert_eq!(
        import_zip(&t.store(), Some(t.src("dir.zip")), false),
        Err(broken)
    );
}

#[test]
fn t15_1_text_args_take_raw_body_and_overwrite_header() {
    let raw = InvokeBody::Raw(MD.as_bytes().to_vec());
    let mut headers = HeaderMap::new();
    assert_eq!(
        text_args(&headers, &raw),
        Ok((MD.as_bytes().to_vec(), false))
    );
    headers.insert(OVERWRITE_HEADER, "1".parse().unwrap());
    assert_eq!(
        text_args(&headers, &raw),
        Ok((MD.as_bytes().to_vec(), true))
    );
    headers.insert(OVERWRITE_HEADER, "yes".parse().unwrap());
    let ipc = AppError::new(ErrorCode::Ipc, &[("cmd", "skills_import_text")]);
    assert_eq!(text_args(&headers, &raw), Err(ipc.clone()));
    let json_body = InvokeBody::Json(json!({ "text": MD }));
    assert_eq!(text_args(&HeaderMap::new(), &json_body), Err(ipc));
}

#[test]
fn t15_1_text_over_paste_limit_is_refused_before_copy() {
    let max = limits::get().skill_paste_max_bytes;
    let size = AppError::new(ErrorCode::FileSize, &[("file", SKILL_FILE), ("limit", "2")]);
    let big = InvokeBody::Raw(vec![b'a'; max + 1]);
    assert_eq!(text_args(&HeaderMap::new(), &big), Err(size));
    let at_max = InvokeBody::Raw(vec![b'a'; max]);
    assert!(text_args(&HeaderMap::new(), &at_max).is_ok());
}

#[test]
fn t15_3_same_name_answers_exists_then_text_resend_overwrites() {
    let t = TempDir::new("exists");
    let s = t.store();
    assert_eq!(import_md(&s, MD, false).status, "saved");
    let changed = MD.replace("Body line", "New body");
    t.put("again/SKILL.md", changed.as_bytes());
    let first = import_folder(&s, Some(t.src("again")), false)
        .unwrap()
        .unwrap();
    let value = serde_json::to_value(&first).unwrap();
    assert_eq!(value["status"], "exists");
    assert!(value.get("row").is_none());
    let text = first.text.expect("text to resend");
    assert!(t.saved("brand-tone").ends_with("Body line\n"));
    let again = import_md(&s, &text, true);
    assert_eq!(again.status, "saved");
    assert!(t.saved("brand-tone").ends_with("New body\n"));
}

#[test]
fn t15_9_export_round_trip_keeps_unknown_front_lines() {
    let t = TempDir::new("export");
    let s = t.store();
    import_md(&s, MD, false);
    let saved = t.saved("brand-tone");
    let out = t.src("out/brand.zip");
    fs::create_dir_all(out.parent().unwrap()).unwrap();
    let asked = Cell::new(String::new());
    let pick = |file: &str| {
        asked.set(file.to_owned());
        Ok(Some(out.clone()))
    };
    let got = export(&s, "Brand-Tone", Lang::Ko, pick).unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(&got).unwrap(),
        json!({ "status": "saved", "file": "brand.zip" })
    );
    assert_eq!(asked.take(), "brand-tone.zip");
    let text = unzip(&out);
    assert_eq!(text, saved);
    assert!(text.contains("license: MIT\n"));
    let other = TempDir::new("export-back");
    let back = import_zip(&other.store(), Some(out), false)
        .unwrap()
        .unwrap();
    assert_eq!((back.status, back.fixed), ("saved", false));
    assert_eq!(other.saved("brand-tone"), saved);
}

#[test]
fn t15_9_builtin_export_uses_language_text() {
    let t = TempDir::new("export-builtin");
    let out = t.src("b.zip");
    let got = export(&t.store(), "sale-copy", Lang::En, |_| Ok(Some(out.clone())));
    assert!(got.unwrap().is_some());
    let text = unzip(&out);
    let (front, body) = split(text.as_bytes()).unwrap();
    let meta = read(&front).unwrap();
    let b = builtin::get("sale-copy").unwrap();
    assert_eq!(meta.title, text_in(Lang::En, b.title_key));
    assert_eq!(meta.description, text_in(Lang::En, b.desc_key));
    assert_eq!(body, b.body);
}

#[test]
fn export_refuses_missing_skill_before_dialog() {
    let t = TempDir::new("export-missing");
    let never = |_: &str| -> Result<Option<PathBuf>, AppError> { panic!("dialog opened") };
    let broken = AppError::new(ErrorCode::FileBroken, &[("file", SKILL_FILE)]);
    assert_eq!(
        export(&t.store(), "nope", Lang::Ko, never),
        Err(broken.clone())
    );
    let long = "a".repeat(limits::get().skill_name_max_chars + 1);
    assert_eq!(export(&t.store(), &long, Lang::Ko, never), Err(broken));
}
