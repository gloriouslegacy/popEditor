// 기본 스킬 켜기 설정 테스트(skill_prefs.rs 의 `mod tests`): T15.11 설정 칸 이상값·쓰기 왕복.
use std::fs;
use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::error::ErrorCode;
use crate::settings::general::Theme;
use crate::settings::Prefs;

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-settings-skill-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    fn load(&self, raw: &Value) -> SettingsStore {
        fs::write(self.file(), raw.to_string()).unwrap();
        SettingsStore::load(&self.0)
    }

    fn file(&self) -> PathBuf {
        self.0.join("settings.json")
    }

    fn root(&self) -> Value {
        serde_json::from_slice(&fs::read(self.file()).unwrap()).unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn builtin(raw: Value) -> BTreeMap<String, bool> {
    from_value(&raw).builtin
}

/// T15.11: 칸이 없으면 빈 맵 = 모두 켬.
#[test]
fn missing_field_is_empty_and_all_on() {
    for raw in [json!(null), json!({}), json!({"builtin": null})] {
        let prefs = from_value(&raw);
        assert_eq!(prefs, SkillPrefs::default(), "{raw}");
        assert!(prefs.builtin_enabled("copy-polish"));
    }
    let tmp = TempDir::new("missing");
    let store = tmp.load(&json!({"formatVersion": 2}));
    assert_eq!(store.get().skills, SkillPrefs::default());
}

/// T15.11: 모양이 다르면 빈 맵(모두 켬).
#[test]
fn wrong_shape_is_empty() {
    for raw in [
        json!([]),
        json!(true),
        json!({"builtin": []}),
        json!({"builtin": "x"}),
    ] {
        assert_eq!(from_value(&raw), SkillPrefs::default(), "{raw}");
    }
}

/// T15.11: bool 아닌 값·이름 형식 밖은 그 항목만 버린다(켬). 기본 4종 밖 이름도 형식이 맞으면 보존.
#[test]
fn odd_entries_are_dropped_one_by_one() {
    let long = "a".repeat(64);
    let raw = json!({"builtin": {
        "copy-polish": false, "sale-copy": "false", "event-notice": 0, "english-polish": null,
        "my-skill": false, (long.clone()): true, ("a".repeat(65)): false, "Copy": false, "a--b": false,
        "-a": false, "a-": false, "": false, "a_b": false, "kö": false,
    }});
    let got = builtin(raw);
    let want = BTreeMap::from([
        ("copy-polish".to_owned(), false),
        ("my-skill".to_owned(), false),
        (long, true),
    ]);
    assert_eq!(got, want);
    let prefs = SkillPrefs { builtin: got };
    assert!(!prefs.builtin_enabled("copy-polish"));
    assert!(prefs.builtin_enabled("sale-copy"));
}

/// 항목은 MAX_ENTRIES 개까지만 읽는다.
#[test]
fn entries_over_cap_are_dropped() {
    let map: serde_json::Map<String, Value> = (0..MAX_ENTRIES + 4)
        .map(|i| (format!("s{i:02}"), json!(false)))
        .collect();
    let got = builtin(json!({ "builtin": map }));
    assert_eq!(got.len(), MAX_ENTRIES);
}

/// T15.11: 이상값이 있어도 나머지 설정은 그대로 읽는다.
#[test]
fn odd_skills_keep_other_settings() {
    let tmp = TempDir::new("odd-keep");
    let raw = json!({"formatVersion": 2, "ai": {"disabled": ["agy"]}, "general": {"theme": "dark"},
        "skills": {"builtin": {"sale-copy": false, "BAD": 1}}});
    let prefs = tmp.load(&raw).get();
    assert_eq!(prefs.disabled, ["agy"]);
    assert_eq!(prefs.general.theme, Theme::Dark);
    let want = BTreeMap::from([("sale-copy".to_owned(), false)]);
    assert_eq!(prefs.skills.builtin, want);
}

/// 끄기·켜기 → 파일에 저장 → 다시 켜도 같다. formatVersion 2, 다른 칸 보존.
#[test]
fn write_round_trip_keeps_other_fields() {
    let tmp = TempDir::new("round-trip");
    let raw = json!({"formatVersion": 2, "ai": {"disabled": ["codex"], "usageFormat": "verbose"},
        "general": {"theme": "light", "language": "en"}});
    let store = tmp.load(&raw);
    let before = store.get();
    store.set_skill_builtin("sale-copy", false).unwrap();
    store.set_skill_builtin("copy-polish", false).unwrap();
    store.set_skill_builtin("copy-polish", true).unwrap();
    let root = tmp.root();
    assert_eq!(root["formatVersion"], 2);
    let want = json!({"builtin": {"copy-polish": true, "sale-copy": false}});
    assert_eq!(root["skills"], want);
    let reloaded = SettingsStore::load(&tmp.0).get();
    assert_eq!(reloaded, store.get());
    assert!(!reloaded.skills.builtin_enabled("sale-copy"));
    assert!(reloaded.skills.builtin_enabled("copy-polish"));
    let skills = SkillPrefs::default();
    assert_eq!(Prefs { skills, ..reloaded }, before);
}

/// 이름 형식 밖은 E_FORMAT(field name), 파일을 쓰지 않는다.
#[test]
fn bad_name_is_e_format_and_not_saved() {
    let tmp = TempDir::new("bad-name");
    let store = SettingsStore::load(&tmp.0);
    let err = store.set_skill_builtin("Copy Polish", false).unwrap_err();
    assert_eq!(err, format_error("name", "copy-polish"));
    assert!(!tmp.file().exists());
    assert_eq!(store.get().skills, SkillPrefs::default());
}

/// 저장 실패는 E_SAVE, 메모리는 이전 값.
#[test]
fn write_failure_is_e_save_and_keeps_values() {
    let tmp = TempDir::new("write-fail");
    let dir = tmp.0.join("data");
    fs::create_dir(&dir).unwrap();
    let store = SettingsStore::load(&dir);
    fs::remove_dir_all(&dir).unwrap();
    let err = store.set_skill_builtin("sale-copy", false).unwrap_err();
    let want = AppError::new(ErrorCode::Save, &[("path", "settings.json")]);
    assert_eq!(err, want);
    assert!(store.get().skills.builtin_enabled("sale-copy"));
}
