// 스킬 저장소 시험(store.rs 의 `mod tests`): T15.3 같은 이름·200개 · T15.4 저장·이름 바꾸기·삭제(백) ·
// T15.9 모르는 앞머리 줄 보존 · T15.12 손상 스킬 목록 제외 · T15.13 기본 스킬 쓰기·삭제 E_READONLY.
use std::fs;

use super::*;
use crate::skills::builtin::BUILTIN_NAMES;
use crate::skills::frontmatter::{When, Where};

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-skill-store-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    fn stores(&self) -> (SkillStore, SettingsStore) {
        (SkillStore::new(&self.0), SettingsStore::load(&self.0))
    }

    fn skill_dir(&self, folder: &str) -> PathBuf {
        self.0.join(DIR).join(folder)
    }

    fn put(&self, folder: &str, text: &str) {
        fs::create_dir_all(self.skill_dir(folder)).expect("skill dir");
        fs::write(self.skill_dir(folder).join(FILE), text).expect("SKILL.md");
    }

    fn text(&self, folder: &str) -> String {
        fs::read_to_string(self.skill_dir(folder).join(FILE)).expect("read SKILL.md")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn meta(name: &str) -> Meta {
    Meta {
        name: name.to_owned(),
        description: "desc".to_owned(),
        title: "Title".to_owned(),
        when: When::Manual,
        place: Where::Both,
        enabled: true,
    }
}

fn skill_md(name: &str) -> String {
    format!("---\nname: {name}\ndescription: d\n---\nbody\n")
}

fn names(list: &[Skill]) -> Vec<&str> {
    list.iter().map(|s| s.meta.name.as_str()).collect()
}

fn mine(list: &[Skill]) -> Vec<&str> {
    names(list).split_off(BUILTIN_NAMES.len())
}

fn dup() -> AppError {
    AppError::new(ErrorCode::DupName, &[])
}

#[test]
fn t15_12_list_is_builtins_then_mine_by_folder_name() {
    let d = TempDir::new("order");
    let (store, settings) = d.stores();
    for name in ["b-two", "a-one"] {
        store.save(meta(name), "body", None).expect("save");
    }
    let list = store.list(&settings).expect("list");
    let mut want: Vec<&str> = BUILTIN_NAMES.to_vec();
    want.extend(["a-one", "b-two"]);
    assert_eq!(names(&list), want);
    assert!(list.iter().all(|s| s.meta.enabled));
    assert_eq!(list.iter().filter(|s| s.builtin).count(), 4);
}

#[test]
fn t15_12_broken_mismatched_and_non_folder_entries_left_out() {
    let d = TempDir::new("broken");
    d.put("good", &skill_md("good"));
    d.put("Upper", &skill_md("upper"));
    d.put("no-front", "just text\n");
    d.put("mismatch", &skill_md("other"));
    d.put("bad-name", &skill_md("Bad_Name"));
    d.put("builtin-copy", &skill_md("copy-polish"));
    d.put("alias", "---\nname: alias\ndescription: *x\n---\nbody\n");
    let cap = limits::get().skill_frontmatter_max_bytes + limits::get().skill_body_max_bytes;
    d.put(
        "too-big",
        &format!("{}{}", skill_md("too-big"), "x".repeat(cap)),
    );
    fs::create_dir_all(d.skill_dir("no-file")).unwrap();
    fs::create_dir_all(d.skill_dir("dir-md").join(FILE)).unwrap();
    fs::write(d.0.join(DIR).join("loose.md"), skill_md("loose")).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(d.skill_dir("good"), d.skill_dir("linked")).unwrap();
        d.put("file-link", "");
        fs::remove_file(d.skill_dir("file-link").join(FILE)).unwrap();
        let target = d.skill_dir("good").join(FILE);
        std::os::unix::fs::symlink(target, d.skill_dir("file-link").join(FILE)).unwrap();
    }
    let (store, settings) = d.stores();
    let list = store
        .list(&settings)
        .expect("broken skills do not fail the list");
    assert_eq!(mine(&list), ["upper", "good"]);
    let got = store.get(&settings, "mismatch").expect_err("broken");
    assert_eq!(got, AppError::new(ErrorCode::FileBroken, &[("file", FILE)]));
    assert_eq!(got.cause(), Some("name differs from folder"));
    assert_eq!(store.get(&settings, "missing"), Ok(None));
}

#[test]
fn t15_4_save_get_round_trip_and_case_insensitive_get() {
    let d = TempDir::new("round");
    let (store, settings) = d.stores();
    let mut m = meta("brand-tone");
    m.when = When::Auto;
    m.place = Where::Generate;
    let saved = store.save(m.clone(), "Be friendly.\n", None).expect("save");
    assert!(!saved.builtin);
    let got = store
        .get(&settings, "BRAND-TONE")
        .expect("get")
        .expect("found");
    assert_eq!((got.meta, got.body.as_str()), (m, "Be friendly.\n"));
    let text = d.text("brand-tone");
    assert!(text.starts_with("---\nname: \"brand-tone\"\n"), "{text}");
    assert!(text.ends_with("---\nBe friendly.\n"), "{text}");
}

#[test]
fn t15_9_edit_keeps_unknown_front_lines() {
    let d = TempDir::new("keep");
    let original = "---\nname: brand-tone\ndescription: d\nlicense: MIT # keep\nmetadata:\n  author: someone\n  popeditor-when: \"auto\"\n---\nold body\n";
    d.put("brand-tone", original);
    let (store, settings) = d.stores();
    let mut m = store.get(&settings, "brand-tone").unwrap().unwrap().meta;
    m.title = "New title".to_owned();
    store
        .save(m.clone(), "new body\n", Some("brand-tone"))
        .expect("edit");
    let text = d.text("brand-tone");
    for line in [
        "license: MIT # keep\n",
        "  author: someone\n",
        "  popeditor-when: \"auto\"\n",
    ] {
        assert!(text.contains(line), "{line} in {text}");
    }
    assert!(
        text.contains("  popeditor-title: \"New title\"\n"),
        "{text}"
    );
    let got = store.get(&settings, "brand-tone").unwrap().unwrap();
    assert_eq!((got.meta, got.body.as_str()), (m, "new body\n"));
}

#[test]
fn t15_4_rename_moves_folder_and_keeps_unknown_lines() {
    let d = TempDir::new("rename");
    d.put(
        "old-name",
        "---\nname: old-name\ndescription: d\nlicense: MIT\n---\nbody\n",
    );
    let (store, settings) = d.stores();
    store
        .save(meta("new-name"), "body\n", Some("OLD-NAME"))
        .expect("rename");
    assert!(!d.skill_dir("old-name").exists());
    assert!(d.text("new-name").contains("license: MIT\n"));
    assert_eq!(mine(&store.list(&settings).unwrap()), ["new-name"]);
}

#[test]
fn t15_4_rename_failure_keeps_old_and_leaves_no_new_folder() {
    let d = TempDir::new("rename-fail");
    d.put("old-name", &skill_md("old-name"));
    fs::create_dir_all(d.0.join(DIR)).unwrap();
    fs::write(d.0.join(DIR).join("blocked"), b"file in the way").unwrap();
    let (store, _) = d.stores();
    let err = store
        .save(meta("blocked"), "body", Some("old-name"))
        .expect_err("mkdir fails");
    assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", DIR)]));
    assert_eq!(d.text("old-name"), skill_md("old-name"));

    // 옛 SKILL.md 를 지우지 못하면(여기서는 폴더) 새 폴더를 지우고 옛 것을 그대로 둔다.
    fs::create_dir_all(d.skill_dir("stuck").join(FILE)).unwrap();
    let err = store
        .save(meta("fresh"), "body", Some("stuck"))
        .expect_err("old remove fails");
    assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", DIR)]));
    assert!(err.cause().is_some_and(|c| c.starts_with("remove old ")));
    assert!(!d.skill_dir("fresh").exists());
    assert!(d.skill_dir("stuck").join(FILE).is_dir());
}

#[test]
fn t15_3_two_hundred_mine_rejects_only_new() {
    let d = TempDir::new("max");
    let max = limits::get().skills_mine_max;
    d.put("s0", &skill_md("s0"));
    for i in 1..max {
        d.put(&format!("s{i}"), "");
    }
    let (store, _) = d.stores();
    let err = store
        .save(meta("one-more"), "body", None)
        .expect_err("full");
    let n = max.to_string();
    let want = AppError::new(ErrorCode::TooMany, &[("field", "skills"), ("n", &n)]);
    assert_eq!(err, want);
    assert!(!d.skill_dir("one-more").exists());
    store
        .save(meta("s0"), "edited", Some("s0"))
        .expect("edit is fine");
}

#[test]
fn t15_3_shell_folder_left_after_delete_is_not_counted() {
    let d = TempDir::new("shell");
    let max = limits::get().skills_mine_max;
    for i in 1..max {
        d.put(&format!("s{i}"), "");
    }
    d.put("kept", &skill_md("kept"));
    fs::write(d.skill_dir("kept").join("notes.txt"), b"x").unwrap();
    let (store, settings) = d.stores();
    store.delete("kept").expect("delete");
    assert_eq!(store.exists("kept"), Ok(false));
    store
        .save(meta("kept"), "again", None)
        .expect("shell is not one of the 200 and its name is free");
    assert!(d.skill_dir("kept").join("notes.txt").is_file());
    let got = store.get(&settings, "kept").unwrap().unwrap();
    assert_eq!(got.body, "again");
}

#[test]
fn t15_4_rename_write_failure_keeps_old_and_the_shell_folder() {
    let d = TempDir::new("rename-write-fail");
    d.put("old-name", &skill_md("old-name"));
    fs::create_dir_all(d.skill_dir("fresh")).unwrap();
    fs::write(d.skill_dir("fresh").join("notes.txt"), b"x").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let (store, _) = d.stores();
        let mode = |m| fs::set_permissions(d.skill_dir("fresh"), fs::Permissions::from_mode(m));
        mode(0o555).unwrap();
        let res = store.save(meta("fresh"), "body", Some("old-name"));
        mode(0o755).unwrap();
        let err = res.expect_err("SKILL.md write fails in a read-only folder");
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", DIR)]));
        assert!(err.cause().is_some_and(|c| c.starts_with("write ")));
        assert!(err.cause().is_some_and(|c| c.ends_with(" undo=ok")));
        assert_eq!(d.text("old-name"), skill_md("old-name"));
        assert!(!d.skill_dir("fresh").join(FILE).exists());
        assert!(d.skill_dir("fresh").join("notes.txt").is_file());
    }
}

#[test]
fn t15_3_same_name_is_case_insensitive_and_builtin_name_is_dup() {
    let d = TempDir::new("dup");
    d.put("Brand", "not a skill\n");
    d.put("other", &skill_md("other"));
    let (store, _) = d.stores();
    assert_eq!(store.exists("brand"), Ok(true));
    assert_eq!(store.exists("BRAND"), Ok(true));
    assert_eq!(store.exists("copy-polish"), Ok(false));
    assert_eq!(store.save(meta("brand"), "b", None), Err(dup()));
    assert_eq!(store.save(meta("brand"), "b", Some("other")), Err(dup()));
    assert_eq!(store.save(meta("copy-polish"), "b", None), Err(dup()));
    store
        .save(meta("brand"), "b", Some("brand"))
        .expect("overwrite in the same folder");
    assert!(d.skill_dir("Brand").join(FILE).is_file());
    assert_eq!(d.text("other"), skill_md("other"));
}

#[test]
fn t15_13_builtin_write_and_delete_are_readonly() {
    let d = TempDir::new("readonly");
    let (store, settings) = d.stores();
    let readonly = Err(AppError::new(ErrorCode::ReadOnly, &[]));
    let res = store.save(meta("copy-polish"), "b", Some("Copy-Polish"));
    assert_eq!(res.map(|_| ()), readonly);
    let res = store.save(meta("mine"), "b", Some("sale-copy"));
    assert_eq!(res.map(|_| ()), readonly);
    assert_eq!(store.delete("EVENT-NOTICE"), readonly);
    assert!(!d.0.join(DIR).exists());
    assert_eq!(store.list(&settings).unwrap().len(), 4);
}

#[test]
fn t15_4_delete_removes_folder_and_is_idempotent() {
    let d = TempDir::new("delete");
    d.put("gone", &skill_md("gone"));
    d.put("extra", &skill_md("extra"));
    fs::write(d.skill_dir("extra").join("notes.txt"), b"x").unwrap();
    let (store, _) = d.stores();
    store.delete("GONE").expect("delete");
    assert!(!d.skill_dir("gone").exists());
    store.delete("gone").expect("again is fine");
    store.delete("extra").expect("delete with other files");
    assert!(!d.skill_dir("extra").join(FILE).exists());
    assert!(d.skill_dir("extra").join("notes.txt").exists());
}

#[test]
fn set_enabled_builtin_goes_to_settings() {
    let d = TempDir::new("on-builtin");
    let (store, settings) = d.stores();
    let row = store.set_enabled(&settings, "Sale-Copy", false).unwrap();
    assert!(row.is_some_and(|s| s.builtin && !s.meta.enabled));
    assert!(!settings.get().skills.builtin_enabled("sale-copy"));
    let list = store.list(&settings).unwrap();
    let off: Vec<_> = list.iter().filter(|s| !s.meta.enabled).collect();
    assert_eq!(off.len(), 1);
    assert!(off.iter().all(|s| s.builtin && s.meta.name == "sale-copy"));
    assert!(!d.0.join(DIR).exists());
}

#[test]
fn set_enabled_mine_changes_only_the_enabled_line() {
    let d = TempDir::new("on-mine");
    let original = "---\nname: mine\ndescription: d\nlicense: MIT\n---\nbody\n";
    d.put("mine", original);
    let (store, settings) = d.stores();
    let row = store
        .set_enabled(&settings, "MINE", false)
        .unwrap()
        .unwrap();
    assert!(!row.meta.enabled);
    let want = "---\nname: mine\ndescription: d\nlicense: MIT\nmetadata:\n  popeditor-enabled: \"false\"\n---\nbody\n";
    assert_eq!(d.text("mine"), want);
    assert_eq!(store.set_enabled(&settings, "nobody", true), Ok(None));
    assert!(settings.get().skills.builtin_enabled("mine"));
}

#[test]
fn paths_stay_inside_the_skills_folder() {
    let d = TempDir::new("escape");
    let (store, settings) = d.stores();
    for name in ["../evil", "a/b", "..", "C:evil", "con"] {
        let err = store.save(meta(name), "b", None).expect_err(name);
        assert!(err.to_string().starts_with("E_FORMAT:"), "{name} {err}");
    }
    store.delete("../..").expect("unknown name is a no-op");
    assert_eq!(store.get(&settings, "../evil"), Ok(None));
    let entries: Vec<_> = fs::read_dir(&d.0)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert!(
        !entries.iter().any(|n| n == "evil" || n == DIR),
        "{entries:?}"
    );
}
