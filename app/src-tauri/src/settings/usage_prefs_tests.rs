// 사용량 표시 설정 테스트(usage_prefs.rs 의 `mod tests`): T13.14, T13.12 의 유지·이상한 값 → 끔, T13.10 의 E_FORMAT.
use std::fs;
use std::path::PathBuf;

use serde_json::json;

use super::super::{build, Ctx, KeyStore, Logins};
use super::*;
use crate::ai::StatusCache;
use crate::error::ErrorCode;

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-settings-usage-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    /// 파일에 쓴 뒤 읽은 값(앱을 켠 것과 같음).
    fn load(&self, raw: &str) -> UsagePrefs {
        fs::write(self.file(), raw).unwrap();
        self.reload()
    }

    fn reload(&self) -> UsagePrefs {
        SettingsStore::load(&self.0).get().usage
    }

    fn file(&self) -> PathBuf {
        self.0.join("settings.json")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn changed() -> UsagePrefs {
    UsagePrefs {
        sub_usage: false,
        usage_display: UsageDisplay::Remaining,
        usage_format: UsageFormat::Verbose,
        usage_hidden: vec![UsageConn::Openrouter, UsageConn::Claude],
    }
}

/// T13.14·T13.12: 기본값 → 네 값 저장 → 다시 켜도 같다. formatVersion 은 2, 칸은 `ai` 아래.
#[test]
fn four_values_survive_restart() {
    let tmp = TempDir::new("restart");
    let store = SettingsStore::load(&tmp.0);
    let shown = serde_json::to_value(store.get().usage).unwrap();
    let defaults = json!({"subUsage": true, "usageDisplay": "used", "usageFormat": "compact", "usageHidden": []});
    assert_eq!(shown, defaults);
    set_usage(&store, &UsageCache::new(), changed()).unwrap();
    assert_eq!((store.get().usage, tmp.reload()), (changed(), changed()));
    let root: Value = serde_json::from_slice(&fs::read(tmp.file()).unwrap()).unwrap();
    assert_eq!(root["formatVersion"], 2);
    let ai = &root["ai"];
    let got = json!([
        ai["subUsage"],
        ai["usageDisplay"],
        ai["usageFormat"],
        ai["usageHidden"]
    ]);
    let want = json!([false, "remaining", "verbose", ["openrouter", "claude"]]);
    assert_eq!(got, want);
}

struct NoKeys;

impl KeyStore for NoKeys {
    fn save(&self, _: &str, _: &str) -> Result<(), AppError> {
        unreachable!("overview only reads")
    }

    fn last4(&self, _: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    fn delete(&self, _: &str) -> Result<(), AppError> {
        unreachable!("overview only reads")
    }
}

/// T13.14: `settings_get` 응답의 `usage` 칸은 저장된 네 값.
#[test]
fn overview_carries_saved_usage() {
    let tmp = TempDir::new("overview");
    let store = SettingsStore::load(&tmp.0);
    let usage = UsageCache::new();
    set_usage(&store, &usage, changed()).unwrap();
    let ctx = Ctx {
        store: &store,
        cache: &StatusCache::new(),
        keys: &NoKeys,
        logins: &Logins::default(),
        usage: &usage,
    };
    let shown = serde_json::to_value(build(&ctx, None).unwrap()).unwrap();
    let want = json!({"subUsage": false, "usageDisplay": "remaining", "usageFormat": "verbose", "usageHidden": ["openrouter", "claude"]});
    assert_eq!(shown["usage"], want);
}

/// T13.14: 칸이 없는 옛 파일(v1·v2)은 기본값.
#[test]
fn missing_fields_read_defaults() {
    let tmp = TempDir::new("missing");
    for raw in [
        r#"{"formatVersion":1,"ai":{"order":["codex"]}}"#,
        r#"{"formatVersion":2,"ai":{"order":["codex"]}}"#,
        r#"{"formatVersion":2}"#,
    ] {
        assert_eq!(tmp.load(raw), UsagePrefs::default(), "{raw}");
    }
}

/// T13.12: `subUsage` 가 참·거짓이 아니면 끔, 나머지 칸은 이상한 칸만 기본값.
#[test]
fn invalid_values_turn_lookup_off_and_default_only_that_field() {
    let tmp = TempDir::new("invalid");
    for bad in [json!("true"), json!(1), json!(null), json!([])] {
        let raw = json!({"formatVersion": 2, "ai": {"subUsage": bad, "usageDisplay": "remaining"}});
        let want = UsagePrefs {
            usage_display: UsageDisplay::Remaining,
            ..lost()
        };
        assert_eq!(tmp.load(&raw.to_string()), want, "{raw}");
    }
    for hidden in [
        json!(["claude", "claude"]),
        json!(["chatgpt"]),
        json!("agy"),
    ] {
        let raw = json!({"formatVersion": 2, "ai": {
            "subUsage": true, "usageDisplay": "left", "usageFormat": "verbose", "usageHidden": hidden,
        }});
        let want = UsagePrefs {
            usage_format: UsageFormat::Verbose,
            ..UsagePrefs::default()
        };
        assert_eq!(tmp.load(&raw.to_string()), want, "{raw}");
    }
}

/// T13.12: 손상·더 새 형식이라 못 읽으면 끔. 손상 뒤 저장 없이 다시 켜도 끔, 파일이 아예 없을 때만 켬.
#[test]
fn unreadable_file_keeps_lookup_off_across_restart() {
    let tmp = TempDir::new("unreadable");
    assert!(tmp.reload().sub_usage);
    assert_eq!(tmp.load(r#"{"formatVersion":3}"#), lost());
    assert_eq!(tmp.load("{broken"), lost());
    assert!(!tmp.file().exists(), "corrupt file is moved aside");
    assert_eq!(tmp.reload(), lost());
    let on = UsagePrefs::default();
    let store = SettingsStore::load(&tmp.0);
    set_usage(&store, &UsageCache::new(), on.clone()).unwrap();
    assert_eq!(tmp.reload(), on);
}

/// 옛 `.corrupt` 가 남아 있어도 settings.json 이 정상이면 그 값을 그대로 쓴다.
#[test]
fn leftover_corrupt_file_does_not_affect_a_good_file() {
    let tmp = TempDir::new("leftover-corrupt");
    fs::write(tmp.0.join("settings.json.corrupt"), "{broken").unwrap();
    let raw = r#"{"formatVersion":2,"ai":{"subUsage":true,"usageDisplay":"remaining","usageHidden":["agy"]}}"#;
    let want = UsagePrefs {
        usage_display: UsageDisplay::Remaining,
        usage_hidden: vec![UsageConn::Agy],
        ..UsagePrefs::default()
    };
    assert_eq!(tmp.load(raw), want);
}

/// T13.10: 자료형이 다른 값·빠진 값(null)·목록 밖·중복은 E_FORMAT(field = 인자 이름), 맞는 값은 그대로.
#[test]
fn args_outside_allowed_values_are_e_format() {
    let good = [
        json!(false),
        json!("remaining"),
        json!("verbose"),
        json!(["openrouter", "claude"]),
    ];
    let call = |a: &[Value; 4]| from_args(&a[0], &a[1], &a[2], &a[3]);
    assert_eq!(call(&good), Ok(changed()));
    let cases = [
        (0, "subUsage", "true", vec![json!("true"), json!(1)]),
        (1, "usageDisplay", "used", vec![json!("Used"), json!(true)]),
        (2, "usageFormat", "compact", vec![json!("full"), json!("")]),
        (
            3,
            "usageHidden",
            r#"["claude","codex"]"#,
            vec![
                json!("claude"),
                json!(["chatgpt"]),
                json!(["claude", "codex", "claude"]),
            ],
        ),
    ];
    for (i, field, example, bad) in cases {
        let want = AppError::new(ErrorCode::Format, &[("field", field), ("example", example)]);
        for v in bad.into_iter().chain([Value::Null]) {
            let mut args = good.clone();
            args[i] = v;
            assert_eq!(call(&args), Err(want.clone()), "{args:?}");
        }
    }
}

/// T13.14: 저장 실패는 E_SAVE, 메모리는 이전 값.
#[test]
fn write_failure_is_e_save_and_keeps_values() {
    let tmp = TempDir::new("write-fail");
    let dir = tmp.0.join("data");
    fs::create_dir(&dir).unwrap();
    let store = SettingsStore::load(&dir);
    fs::remove_dir_all(&dir).unwrap();
    let err = set_usage(&store, &UsageCache::new(), changed()).unwrap_err();
    let want = AppError::new(ErrorCode::Save, &[("path", "settings.json")]);
    assert_eq!(err, want);
    assert_eq!(store.get().usage, UsagePrefs::default());
}
