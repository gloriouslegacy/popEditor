// 스킬 관리 명령 직접 호출 시험(commands.rs 의 `mod tests`): T15.4 목록·저장·이름 바꾸기·삭제·켜기 ·
// T15.3 같은 이름 `exists`·덮어쓰기·기본 이름·200개 · T15.13 저장 경계(제목 60/61·설명 200/201·본문 상한·예약 이름·
// 기본 스킬 E_READONLY) · 오류 params 에 사용자 값 없음 · 기본 스킬 켜기는 4종 이름만 settings 에.
use std::fs;
use std::path::PathBuf;

use popeditor_core::limits;
use serde_json::{json, Value};

use super::input::{format_error, range_error as range};
use super::*;

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-skill-cmds-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    fn stores(&self) -> (SkillStore, SettingsStore) {
        (SkillStore::new(&self.0), SettingsStore::load(&self.0))
    }

    fn put(&self, folder: &str, text: &str) {
        let dir = self.0.join("skills").join(folder);
        fs::create_dir_all(&dir).expect("skill dir");
        fs::write(dir.join("SKILL.md"), text).expect("SKILL.md");
    }

    fn folders(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.0.join("skills")) else {
            return Vec::new();
        };
        let mut out: Vec<String> = entries
            .map(|e| e.expect("entry").file_name().into_string().expect("utf-8"))
            .collect();
        out.sort();
        out
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

/// 화면이 보내는 모양 그대로(camelCase·`where`) 저장 폼 값을 만든다.
fn input(original: Option<&str>, name: &str, body: &str, overwrite: bool) -> SkillInput {
    serde_json::from_value(json!({
        "original": original, "name": name, "title": "Title", "description": "desc",
        "body": body, "when": "manual", "where": ["generate", "edit"], "overwrite": overwrite,
    }))
    .expect("input shape")
}

fn with(name: &str, key: &str, value: Value) -> SkillInput {
    let mut v = json!({
        "original": null, "name": name, "title": "Title", "description": "desc",
        "body": "body", "when": "manual", "where": ["generate"], "overwrite": false,
    });
    v[key] = value;
    serde_json::from_value(v).expect("input shape")
}

fn saved_row(out: SaveOutcome) -> SkillRow {
    assert_eq!(out.status, "saved");
    out.row.expect("saved row")
}

fn body_of(store: &SkillStore, settings: &SettingsStore, name: &str) -> Option<String> {
    get(store, settings, name).expect("get").map(|d| d.body)
}

#[test]
fn t15_4_save_list_get_rename_delete_by_direct_call() {
    let d = TempDir::new("crud");
    let (store, settings) = d.stores();
    let row =
        saved_row(save(&store, &settings, input(None, "brand-tone", "first", false)).unwrap());
    assert_eq!(
        (row.name.as_str(), row.body_bytes, row.builtin),
        ("brand-tone", 5, false)
    );
    let rows = list(&store, &settings).unwrap();
    assert_eq!(rows.len(), builtin::BUILTIN_NAMES.len() + 1);
    assert_eq!(rows.last(), Some(&row));
    assert_eq!(
        body_of(&store, &settings, "Brand-Tone").as_deref(),
        Some("first")
    );

    let renamed = input(Some("brand-tone"), "brand-voice", "second", false);
    saved_row(save(&store, &settings, renamed).unwrap());
    assert_eq!(d.folders(), ["brand-voice"]);
    assert_eq!(body_of(&store, &settings, "brand-tone"), None);
    assert_eq!(
        body_of(&store, &settings, "brand-voice").as_deref(),
        Some("second")
    );

    delete(&store, "brand-voice").unwrap();
    delete(&store, "brand-voice").unwrap();
    assert_eq!(body_of(&store, &settings, "brand-voice"), None);
    assert!(d.folders().is_empty());
}

#[test]
fn row_and_doc_json_shape_matches_ipc() {
    let d = TempDir::new("shape");
    let (store, settings) = d.stores();
    save(&store, &settings, with("mine", "where", json!(["edit"]))).unwrap();
    let rows = serde_json::to_value(list(&store, &settings).unwrap()).unwrap();
    let first = &rows[0];
    assert_eq!(first["name"], "copy-polish");
    assert_eq!(first["titleKey"], "L_SKILL_BUILTIN_COPY_POLISH_TITLE");
    assert_eq!(first["descriptionKey"], "L_SKILL_BUILTIN_COPY_POLISH_DESC");
    assert_eq!(
        (first["builtin"].clone(), first["enabled"].clone()),
        (json!(true), json!(true))
    );
    assert_eq!(first["where"], json!(["generate", "edit"]));
    let mine = &rows[4];
    assert!(mine.get("titleKey").is_none() && mine.get("descriptionKey").is_none());
    assert_eq!(
        (mine["when"].clone(), mine["where"].clone()),
        (json!("manual"), json!(["edit"]))
    );
    assert_eq!(mine["bodyBytes"], 4);
    let doc = serde_json::to_value(get(&store, &settings, "mine").unwrap()).unwrap();
    assert_eq!(
        (doc["name"].clone(), doc["body"].clone()),
        (json!("mine"), json!("body"))
    );
    let exists = save(&store, &settings, with("mine", "where", json!(["edit"]))).unwrap();
    assert_eq!(
        serde_json::to_value(exists).unwrap(),
        json!({ "status": "exists" })
    );
}

#[test]
fn set_enabled_mine_missing_and_edit_keeps_enabled() {
    let d = TempDir::new("enable");
    let (store, settings) = d.stores();
    save(&store, &settings, input(None, "brand-tone", "b", false)).unwrap();
    let row = set_enabled(&store, &settings, "brand-tone", false)
        .unwrap()
        .unwrap();
    assert!(!row.enabled);
    assert_eq!(
        set_enabled(&store, &settings, "nothing-here", true).unwrap(),
        None
    );
    let edited = saved_row(
        save(
            &store,
            &settings,
            input(Some("brand-tone"), "brand-tone", "c", false),
        )
        .unwrap(),
    );
    assert!(!edited.enabled);
    let fresh = saved_row(save(&store, &settings, input(None, "new-one", "n", false)).unwrap());
    assert!(fresh.enabled);
}

#[test]
fn builtin_enabled_writes_only_the_four_names_to_settings() {
    let d = TempDir::new("builtin-enable");
    let (store, settings) = d.stores();
    let row = set_enabled(&store, &settings, "COPY-POLISH", false)
        .unwrap()
        .unwrap();
    assert_eq!(
        (row.name.as_str(), row.enabled, row.builtin),
        ("copy-polish", false, true)
    );
    assert_eq!(
        set_enabled(&store, &settings, "not-builtin", false).unwrap(),
        None
    );
    let long = "a".repeat(65);
    assert!(set_enabled(&store, &settings, &long, false).is_err());
    let file = fs::read_to_string(d.0.join("settings.json")).expect("settings written");
    let saved: Value = serde_json::from_str(&file).unwrap();
    assert_eq!(saved["skills"]["builtin"], json!({ "copy-polish": false }));
    assert!(!file.contains("not-builtin") && !file.contains(&long));
    assert!(!list(&store, &settings).unwrap()[0].enabled);
}

#[test]
fn t15_13_field_limits_at_the_boundary() {
    let d = TempDir::new("limits");
    let (store, settings) = d.stores();
    let max = limits::get().skill_body_max_bytes;
    let ok = [
        with("t60", "title", json!("t".repeat(60))),
        with("d200", "description", json!("d".repeat(200))),
        with("b-max", "body", json!("b".repeat(max))),
        with("k60", "title", json!("\u{AC00}".repeat(60))),
    ];
    for i in ok {
        saved_row(save(&store, &settings, i).unwrap());
    }
    let bad = [
        (
            with("t61", "title", json!("t".repeat(61))),
            range("title", 1, 60),
        ),
        (
            with("k61", "title", json!("\u{AC00}".repeat(61))),
            range("title", 1, 60),
        ),
        (
            with("k81", "title", json!("\u{AC00}".repeat(81))),
            range("title", 1, 60),
        ),
        (
            with("d201", "description", json!("d".repeat(201))),
            range("description", 0, 200),
        ),
        (
            with("d801", "description", json!("d".repeat(801))),
            range("description", 0, 200),
        ),
        (
            with("b-over", "body", json!("b".repeat(max + 1))),
            range("body", 1, max),
        ),
        (with("b-empty", "body", json!("")), range("body", 1, max)),
        (with("w0", "where", json!([])), range("where", 1, 2)),
        (
            with("w3", "where", json!(["edit", "edit", "edit"])),
            range("where", 1, 2),
        ),
        (
            with("w-dup", "where", json!(["edit", "edit"])),
            format_error("where", "generate"),
        ),
        (
            with("w-bad", "where", json!(["print"])),
            format_error("where", "generate"),
        ),
        (
            with("when-bad", "when", json!("always")),
            format_error("when", "manual"),
        ),
        (
            with("con", "body", json!("b")),
            format_error("name", "L_SKILL_NAME_RESERVED"),
        ),
        (
            with(&"a".repeat(65), "body", json!("b")),
            format_error("name", "L_SKILL_NAME_EXAMPLE"),
        ),
        (
            with("Bad_Name", "body", json!("b")),
            format_error("name", "L_SKILL_NAME_EXAMPLE"),
        ),
    ];
    for (i, want) in bad {
        assert_eq!(save(&store, &settings, i).unwrap_err(), want);
    }
    assert_eq!(d.folders(), ["b-max", "d200", "k60", "t60"]);
}

#[test]
fn t15_13_builtin_write_and_delete_are_readonly() {
    let d = TempDir::new("readonly");
    let (store, settings) = d.stores();
    let readonly = AppError::new(ErrorCode::ReadOnly, &[]);
    for original in ["copy-polish", "Sale-Copy"] {
        let edit = input(Some(original), "my-copy", "b", true);
        assert_eq!(save(&store, &settings, edit).unwrap_err(), readonly);
    }
    assert_eq!(delete(&store, "event-notice").unwrap_err(), readonly);
    let doc = get(&store, &settings, "english-polish")
        .unwrap()
        .expect("builtin doc");
    assert!(doc.row.builtin && !doc.body.is_empty());
    assert!(d.folders().is_empty());
}

#[test]
fn t15_3_same_name_exists_then_overwrite() {
    let d = TempDir::new("same-name");
    let (store, settings) = d.stores();
    save(&store, &settings, input(None, "brand-tone", "old", false)).unwrap();
    let again = save(&store, &settings, input(None, "brand-tone", "new", false)).unwrap();
    assert_eq!((again.status, again.row), ("exists", None));
    assert_eq!(
        body_of(&store, &settings, "brand-tone").as_deref(),
        Some("old")
    );
    saved_row(save(&store, &settings, input(None, "brand-tone", "new", true)).unwrap());
    assert_eq!(
        body_of(&store, &settings, "brand-tone").as_deref(),
        Some("new")
    );

    save(&store, &settings, input(None, "a-one", "a", false)).unwrap();
    let onto = |overwrite| input(Some("a-one"), "brand-tone", "moved", overwrite);
    assert_eq!(
        save(&store, &settings, onto(false)).unwrap().status,
        "exists"
    );
    assert_eq!(d.folders(), ["a-one", "brand-tone"]);
    saved_row(save(&store, &settings, onto(true)).unwrap());
    assert_eq!(d.folders(), ["brand-tone"]);
    assert_eq!(
        body_of(&store, &settings, "brand-tone").as_deref(),
        Some("moved")
    );

    let dup = AppError::new(ErrorCode::DupName, &[]);
    assert_eq!(
        save(&store, &settings, input(None, "sale-copy", "b", true)).unwrap_err(),
        dup
    );
}

#[test]
fn t15_3_broken_folder_with_the_same_name_asks_then_overwrites() {
    let d = TempDir::new("broken");
    let (store, settings) = d.stores();
    d.put("broken-one", "not a skill file");
    assert_eq!(
        list(&store, &settings).unwrap().len(),
        builtin::BUILTIN_NAMES.len()
    );
    let first = save(&store, &settings, input(None, "broken-one", "fixed", false)).unwrap();
    assert_eq!(first.status, "exists");
    saved_row(save(&store, &settings, input(None, "broken-one", "fixed", true)).unwrap());
    assert_eq!(
        body_of(&store, &settings, "broken-one").as_deref(),
        Some("fixed")
    );
}

#[test]
fn t15_3_two_hundred_mine_rejects_only_new() {
    let d = TempDir::new("cap");
    let (store, settings) = d.stores();
    let max = limits::get().skills_mine_max;
    for i in 0..max {
        d.put(
            &format!("s-{i}"),
            &format!("---\nname: s-{i}\ndescription: d\n---\nbody\n"),
        );
    }
    let n = max.to_string();
    let too_many = AppError::new(
        ErrorCode::TooMany,
        &[("field", "skills"), ("n", n.as_str())],
    );
    let new = save(&store, &settings, input(None, "one-more", "b", true));
    assert_eq!(new.unwrap_err(), too_many);
    saved_row(
        save(
            &store,
            &settings,
            input(Some("s-0"), "s-0", "edited", false),
        )
        .unwrap(),
    );
    saved_row(save(&store, &settings, input(None, "s-1", "over", true)).unwrap());
    saved_row(
        save(
            &store,
            &settings,
            input(Some("s-2"), "s-renamed", "r", false),
        )
        .unwrap(),
    );
    assert_eq!(d.folders().len(), max);
}

#[test]
fn error_params_never_carry_user_values() {
    let d = TempDir::new("params");
    let (store, settings) = d.stores();
    let mark = "zqxmark";
    let bad = [
        with("Zqxmark", "body", json!("b")),
        with("ok-name", "title", json!(format!("{mark}\n"))),
        with("ok-name", "description", json!(format!("{mark}\u{202E}"))),
        with("ok-name", "when", json!(mark)),
        with("ok-name", "where", json!([mark])),
        with(&format!("{mark}-{}", "a".repeat(64)), "body", json!("b")),
    ];
    for i in bad {
        let err = save(&store, &settings, i).unwrap_err();
        let wire = serde_json::to_string(&err).unwrap();
        assert!(!wire.to_lowercase().contains(mark), "{wire}");
    }
    let long = format!("{mark}{}", "a".repeat(64));
    for err in [
        get(&store, &settings, &long).err(),
        delete(&store, &long).err(),
        set_enabled(&store, &settings, &long, true).err(),
    ] {
        let wire = serde_json::to_string(&err.expect("long name rejected")).unwrap();
        assert!(!wire.contains(mark), "{wire}");
    }
}
