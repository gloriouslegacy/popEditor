// 마지막 출력 폴더 설정 테스트(export_prefs.rs 의 `mod tests`): 왕복·없는 칸·옛 파일·상대 경로 거부.
use std::fs;

use serde_json::json;

use super::*;
use crate::error::ErrorCode;
use crate::settings::Prefs;

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-settings-export-{pid}-{name}"));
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

fn out_dir() -> PathBuf {
    std::env::temp_dir().join("popEditor out")
}

/// 저장 → 파일 `export.lastDir` → 새 Store 로 다시 읽어 같다. 다른 칸은 그대로.
#[test]
fn last_dir_round_trip() {
    let tmp = TempDir::new("round-trip");
    let store = tmp.load(&json!({"formatVersion": 2, "general": {"theme": "light"}}));
    let before = store.get();
    store.set_last_dir(&out_dir()).unwrap();
    let root = tmp.root();
    assert_eq!(root["formatVersion"], 2);
    assert_eq!(
        root["export"],
        json!({"lastDir": out_dir().to_str().unwrap()})
    );
    let reloaded = SettingsStore::load(&tmp.0);
    assert_eq!(reloaded.get_last_dir(), Some(out_dir()));
    assert_eq!(reloaded.get(), store.get());
    let export = ExportPrefs::default();
    assert_eq!(
        Prefs {
            export,
            ..reloaded.get()
        },
        before
    );
}

/// 칸이 없으면 없음(경고 대상 아님).
#[test]
fn missing_field_is_none() {
    for raw in [json!(null), json!({}), json!({"lastDir": null})] {
        assert_eq!(from_value(&raw), ExportPrefs::default(), "{raw}");
    }
    let tmp = TempDir::new("missing");
    let store = SettingsStore::load(&tmp.0);
    assert_eq!(store.get_last_dir(), None);
    assert!(!tmp.file().exists(), "reading does not write");
}

/// `export` 칸이 없던 옛 v2 파일을 그대로 읽고, 다음 저장에 다른 칸을 잃지 않는다.
#[test]
fn old_file_without_export_reads_as_before() {
    let tmp = TempDir::new("old-file");
    let raw = json!({"formatVersion": 2, "ai": {"order": ["codex", "claude", "agy"]},
        "skills": {"builtin": {"sale-copy": false}}, "general": {"language": "en"}});
    let store = tmp.load(&raw);
    assert_eq!(store.get_last_dir(), None);
    let before = store.get();
    assert_eq!(before.order, ["codex", "claude", "agy"]);
    assert!(!before.skills.builtin_enabled("sale-copy"));
    assert_eq!(fs::read(tmp.file()).unwrap(), raw.to_string().as_bytes());
    store.set_last_dir(&out_dir()).unwrap();
    let after = SettingsStore::load(&tmp.0).get();
    assert_eq!(after.order, before.order);
    assert_eq!(after.skills, before.skills);
    assert_eq!(after.general, before.general);
}

/// 상대 경로·빈 값·너무 긴 값·문자열 아님·모양 틀림은 읽을 때 없음.
#[test]
fn bad_values_read_as_none() {
    let long = std::env::temp_dir().join("a".repeat(MAX_DIR_BYTES));
    let bad = [
        json!({"lastDir": "out/posters"}),
        json!({"lastDir": ""}),
        json!({"lastDir": long.to_str().unwrap()}),
        json!({"lastDir": r"\\server\share"}),
        json!({"lastDir": 42}),
        json!("/tmp"),
    ];
    for raw in bad {
        assert_eq!(from_value(&raw), ExportPrefs::default(), "{raw}");
    }
    let tmp = TempDir::new("bad-file");
    let store = tmp.load(&json!({"formatVersion": 2, "export": {"lastDir": "posters"}}));
    assert_eq!(store.get_last_dir(), None);
}

/// 상대 경로·빈 값·너무 긴 값은 저장 거부 E_SAVE, 파일을 쓰지 않고 메모리는 이전 값.
#[test]
fn set_rejects_relative_empty_and_long() {
    let tmp = TempDir::new("set-reject");
    let store = SettingsStore::load(&tmp.0);
    let long = std::env::temp_dir().join("a".repeat(MAX_DIR_BYTES));
    let want = AppError::new(ErrorCode::Save, &[("path", "settings.json")]);
    let network = [r"\\server\share", r"\\?\C:\x", r"\\.\COM1"].map(Path::new);
    for path in [Path::new("posters"), Path::new(""), long.as_path()]
        .into_iter()
        .chain(network)
    {
        assert_eq!(store.set_last_dir(path).unwrap_err(), want, "{path:?}");
    }
    assert!(!tmp.file().exists());
    store.set_last_dir(&out_dir()).unwrap();
    assert_eq!(store.set_last_dir(Path::new("posters")).unwrap_err(), want);
    assert_eq!(store.get_last_dir(), Some(out_dir()));
}
