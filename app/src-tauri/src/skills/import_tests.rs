// 가져오기 공통 흐름 시험(import.rs 의 `mod tests`): T15.1 폴더·붙여넣기·zip 결과 · T15.2 SKILL.md 밖 파일 미저장·개수 ·
// T15.3 같은 이름 확인·덮어쓰기(교체)·기본 이름 거부·200개 · T15.14 고쳐서 받기.
use std::fs;

use super::*;
use crate::skills::frontmatter::{Meta, When};

const BODY: &str = "Body line\n";

/// 테스트마다 다른 폴더(가져올 폴더 `src` + 데이터 폴더 `data`, 끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-skill-import-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(dir.join("src")).expect("create test dir");
        Self(dir)
    }

    fn store(&self) -> SkillStore {
        SkillStore::new(&self.0.join("data"))
    }

    fn src(&self) -> PathBuf {
        self.0.join("src")
    }

    fn put(&self, rel: &str, text: &str) {
        let path = self.src().join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, text).expect("write");
    }

    fn saved(&self, name: &str) -> String {
        let file = self
            .0
            .join("data")
            .join("skills")
            .join(name)
            .join(SKILL_FILE);
        fs::read_to_string(file).expect("saved SKILL.md")
    }

    fn saved_files(&self, name: &str) -> usize {
        let dir = self.0.join("data").join("skills").join(name);
        fs::read_dir(dir).expect("saved dir").count()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn md(name: &str) -> String {
    format!("---\nname: {name}\ndescription: d\nlicense: MIT\n---\n{BODY}")
}

fn broken_err() -> AppError {
    AppError::new(ErrorCode::FileBroken, &[("file", SKILL_FILE)])
}

fn saved_name(out: &ImportOutcome) -> &str {
    match &out.imported {
        Imported::Saved(s) => &s.meta.name,
        Imported::Exists { .. } => panic!("expected saved"),
    }
}

#[test]
fn folder_top_saves_only_skill_md_and_counts_other_files() {
    let t = TempDir::new("top");
    t.put("SKILL.md", &md("brand-voice"));
    t.put("ref.md", "ref");
    t.put("scripts/run.sh", "echo");
    t.put("deep/er/SKILL.md", &md("other"));
    let out = import_folder(&t.store(), &t.src(), false).expect("import");
    assert_eq!(
        (saved_name(&out), out.skipped, out.fixed),
        ("brand-voice", 3, false)
    );
    assert_eq!(t.saved("brand-voice"), md("brand-voice"));
    assert_eq!(t.saved_files("brand-voice"), 1);
}

#[test]
fn folder_one_level_down_is_found() {
    let t = TempDir::new("down");
    t.put("brand-voice/SKILL.md", &md("brand-voice"));
    t.put("README.md", "readme");
    let out = import_folder(&t.store(), &t.src(), false).expect("import");
    assert_eq!((saved_name(&out), out.skipped), ("brand-voice", 1));
}

#[test]
fn folder_without_one_skill_md_is_broken() {
    let t = TempDir::new("none");
    t.put("deep/er/SKILL.md", &md("a"));
    t.put("skill.md", &md("a"));
    assert_eq!(
        import_folder(&t.store(), &t.src(), false),
        Err(broken_err())
    );
    let t = TempDir::new("two");
    t.put("SKILL.md", &md("a"));
    t.put("b/SKILL.md", &md("b"));
    assert_eq!(
        import_folder(&t.store(), &t.src(), false),
        Err(broken_err())
    );
}

#[test]
fn folder_skill_md_not_regular_file_is_broken() {
    let t = TempDir::new("notfile");
    fs::create_dir_all(t.src().join("SKILL.md")).expect("dir");
    assert_eq!(
        import_folder(&t.store(), &t.src(), false),
        Err(broken_err())
    );
}

#[test]
fn folder_links_are_not_followed() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let t = TempDir::new("links");
        t.put("outside/SKILL.md", &md("outside"));
        let src = t.src().join("pick");
        fs::create_dir_all(&src).expect("pick");
        symlink(t.src().join("outside"), src.join("linked")).expect("dir link");
        assert_eq!(import_folder(&t.store(), &src, false), Err(broken_err()));
        symlink(t.src().join("outside/SKILL.md"), src.join(SKILL_FILE)).expect("file link");
        assert_eq!(import_folder(&t.store(), &src, false), Err(broken_err()));
    }
}

#[test]
fn folder_scan_stops_past_entry_limit() {
    let t = TempDir::new("many");
    let max = limits::get().skill_folder_scan_max_entries;
    assert_eq!(max, 5000);
    t.put("SKILL.md", &md("brand-voice"));
    for i in 1..max {
        t.put(&format!("f{i}"), "");
    }
    let out = import_folder(&t.store(), &t.src(), false).expect("exactly at limit");
    assert_eq!(out.skipped, max - 1);
    t.put("one-more", "");
    let n = max.to_string();
    let want = AppError::new(ErrorCode::TooMany, &[("field", "entries"), ("n", &n)]);
    assert_eq!(import_folder(&t.store(), &t.src(), true), Err(want));
}

#[test]
fn folder_skill_md_over_cap_is_file_size() {
    let t = TempDir::new("big");
    let l = limits::get();
    let cap = l.skill_body_max_bytes + l.skill_frontmatter_max_bytes;
    t.put("SKILL.md", &format!("{}{}", md("a"), "x".repeat(cap)));
    let want = AppError::new(
        ErrorCode::FileSize,
        &[("file", SKILL_FILE), ("limit", "0.125")],
    );
    assert_eq!(import_folder(&t.store(), &t.src(), false), Err(want));
}

#[test]
fn paste_over_2mb_is_refused_before_reading() {
    let t = TempDir::new("paste-big");
    let max = limits::get().skill_paste_max_bytes;
    assert_eq!(max, 2 << 20);
    let want = AppError::new(ErrorCode::FileSize, &[("file", SKILL_FILE), ("limit", "2")]);
    assert_eq!(
        import_text(&t.store(), &vec![b'x'; max + 1], false),
        Err(want)
    );
    assert_eq!(
        import_text(&t.store(), &vec![b'x'; max], false),
        Err(broken_err())
    );
}

#[test]
fn paste_bad_utf8_or_no_front_is_broken() {
    let t = TempDir::new("paste-bad");
    let mut bad = md("a").into_bytes();
    bad.extend_from_slice(b"\xff\xfe");
    assert_eq!(import_text(&t.store(), &bad, false), Err(broken_err()));
    assert_eq!(
        import_text(&t.store(), BODY.as_bytes(), false),
        Err(broken_err())
    );
    let no_name = b"---\ndescription: d\n---\nok\n";
    assert_eq!(import_text(&t.store(), no_name, false), Err(broken_err()));
}

#[test]
fn import_fixes_name_description_and_when() {
    let t = TempDir::new("fixed");
    let text = format!(
        "---\nname: Brand_Voice\ndescription: {}\nmetadata:\n  popeditor-title: \"Brand tone\"\n  popeditor-when: \"auto\"\n---\n{BODY}",
        "d".repeat(350)
    );
    let out = import_text(&t.store(), text.as_bytes(), false).expect("import");
    let Imported::Saved(skill) = &out.imported else {
        panic!("expected saved");
    };
    assert!(out.fixed);
    let m = &skill.meta;
    assert_eq!(
        (m.name.as_str(), m.title.as_str()),
        ("brand-voice", "Brand tone")
    );
    assert_eq!(
        (m.description.clone(), m.when),
        ("d".repeat(200), When::Manual)
    );
    let again = import_text(&t.store(), t.saved("brand-voice").as_bytes(), true).expect("again");
    assert_eq!((again.fixed, saved_name(&again)), (false, "brand-voice"));
}

#[test]
fn import_cuts_written_title_at_60_chars_and_saves_it() {
    let t = TempDir::new("long-title");
    for (long, cut) in [
        ("t".repeat(70), "t".repeat(60)),
        ("가".repeat(61), "가".repeat(60)),
    ] {
        let text = format!(
            "---\nname: brand-voice\ndescription: d\nmetadata:\n  popeditor-title: \"{long}\"\n---\n{BODY}"
        );
        let out = import_text(&t.store(), text.as_bytes(), true).expect("import");
        let Imported::Saved(skill) = &out.imported else {
            panic!("expected saved");
        };
        assert_eq!((skill.meta.title.as_str(), out.fixed), (cut.as_str(), true));
        let saved = t.saved("brand-voice");
        assert!(saved.contains(&format!("  popeditor-title: \"{cut}\"\n")));
        assert!(!saved.contains(&long));
    }
}

#[test]
fn same_name_asks_then_overwrite_replaces_whole_front() {
    let t = TempDir::new("exists");
    let old = "---\nname: brand-voice\ndescription: old\nold-key: x\n---\nold body\n";
    t.put("SKILL.md", old);
    import_folder(&t.store(), &t.src(), false).expect("first");
    let new = md("Brand-Voice");
    let out = import_text(&t.store(), new.as_bytes(), false).expect("second");
    let Imported::Exists { text } = &out.imported else {
        panic!("expected exists");
    };
    assert_eq!((out.name.as_str(), out.fixed), ("brand-voice", true));
    assert_eq!(t.saved("brand-voice"), old);
    let out = import_text(&t.store(), text.as_bytes(), true).expect("overwrite");
    assert_eq!(saved_name(&out), "brand-voice");
    assert_eq!(t.saved("brand-voice"), *text);
    assert!(!t.saved("brand-voice").contains("old-key"));
    assert!(t.saved("brand-voice").contains("license: MIT"));
}

#[test]
fn builtin_name_is_dup_name_even_with_overwrite() {
    let t = TempDir::new("builtin");
    let dup = Err(AppError::new(ErrorCode::DupName, &[]));
    assert_eq!(
        import_text(&t.store(), md("Copy_Polish").as_bytes(), true),
        dup
    );
}

#[test]
fn zip_result_keeps_skipped_count() {
    let t = TempDir::new("zip");
    let found = ZipFound {
        skill_md: md("brand-voice").into_bytes(),
        skipped: 4,
    };
    let out = import_zip(&t.store(), found, false).expect("import");
    assert_eq!((saved_name(&out), out.skipped), ("brand-voice", 4));
}

#[test]
fn save_imported_checks_same_name_and_limit_like_save() {
    let t = TempDir::new("limit");
    let store = t.store();
    let max = limits::get().skills_mine_max;
    for i in 0..max {
        import_text(&store, md(&format!("s{i}")).as_bytes(), false).expect("fill");
    }
    let n = max.to_string();
    let full = AppError::new(ErrorCode::TooMany, &[("field", "skills"), ("n", &n)]);
    assert_eq!(
        import_text(&store, md("new-one").as_bytes(), true),
        Err(full)
    );
    let out = import_text(&store, md("s0").as_bytes(), true).expect("overwrite at limit");
    assert_eq!(saved_name(&out), "s0");
    let text = md("s1");
    let (front, body) = split(text.as_bytes()).expect("split");
    let meta = read(&front).expect("read");
    let dup = Err(AppError::new(ErrorCode::DupName, &[]));
    assert_eq!(store.save_imported(&front, meta, body, false), dup);
}

/// 앞머리가 정확히 상한인 SKILL.md.
fn at_front_limit(name_line: &str) -> String {
    let max = limits::get().skill_frontmatter_max_bytes;
    let head = format!("{name_line}\ndescription: d\nlicense: ");
    let pad = "x".repeat(max - head.len() - 1);
    format!("---\n{head}{pad}\n---\n{BODY}")
}

fn size_err() -> AppError {
    AppError::new(
        ErrorCode::FileSize,
        &[("file", SKILL_FILE), ("limit", "0.125")],
    )
}

#[test]
fn import_refuses_front_grown_past_limit_by_fixes() {
    let t = TempDir::new("front-grow");
    let store = t.store();
    let fits = at_front_limit("name: brand-voice");
    let out = import_text(&store, fits.as_bytes(), false).expect("exactly at limit");
    assert_eq!((saved_name(&out), out.fixed), ("brand-voice", false));
    let grown = at_front_limit("name: Brand_Voice");
    for overwrite in [false, true] {
        assert_eq!(
            import_text(&store, grown.as_bytes(), overwrite),
            Err(size_err())
        );
    }
    assert_eq!(t.saved("brand-voice"), fits);
    let other = at_front_limit("name: Other_One");
    assert_eq!(
        import_text(&store, other.as_bytes(), false),
        Err(size_err())
    );
    assert!(!t.0.join("data/skills/other-one").exists());
}

#[test]
fn edit_save_refuses_front_grown_past_limit() {
    let t = TempDir::new("edit-grow");
    let store = t.store();
    let fits = at_front_limit("name: brand-voice");
    let out = import_text(&store, fits.as_bytes(), false).expect("import");
    let Imported::Saved(skill) = out.imported else {
        panic!("expected saved");
    };
    let meta = Meta {
        title: "New title".to_owned(),
        ..skill.meta
    };
    assert_eq!(store.save(meta, BODY, Some("brand-voice")), Err(size_err()));
    assert_eq!(t.saved("brand-voice"), fits);
}

#[test]
fn save_imported_rereads_front_before_writing() {
    let t = TempDir::new("reread");
    let store = t.store();
    let text = md("brand-voice");
    let (front, body) = split(text.as_bytes()).expect("split");
    let meta = read(&front).expect("read");
    for bad in [
        "name: other\ndescription: d\n",
        "name: &a brand-voice\ndescription: *a\n",
    ] {
        assert_eq!(
            store.save_imported(bad, meta.clone(), body, false),
            Err(broken_err())
        );
    }
    let max = limits::get().skill_frontmatter_max_bytes;
    let big = format!("{front}x: {}\n", "x".repeat(max));
    assert_eq!(
        store.save_imported(&big, meta.clone(), body, false),
        Err(size_err())
    );
    assert!(!t.0.join("data/skills/brand-voice").exists());
    store
        .save_imported(&front, meta, body, false)
        .expect("checked front saves");
    assert_eq!(t.saved("brand-voice"), text);
}
