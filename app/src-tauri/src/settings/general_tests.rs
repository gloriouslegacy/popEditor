// 일반 항목 명령 테스트(general_commands.rs 의 `mod tests`): T12.24 백엔드 — 기본값·저장·재시작 왕복·목록 밖 거부·
// 쓰기 실패·다른 칸 보존·창 테마 값. T14.2(언어 읽기)·T14.8(언어 목록 밖).
use std::fs;
use std::path::PathBuf;

use serde_json::json;

use super::super::{build, Ctx, KeyStore, Logins};
use super::*;
use crate::ai::usage::UsageCache;
use crate::ai::StatusCache;
use crate::error::ErrorCode;
use crate::settings::general::{from_value, ChatFont, Language};

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-settings-general-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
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

fn changed() -> General {
    General {
        theme: Theme::Dark,
        chat_font: ChatFont::Large,
        spellcheck: false,
        auto_update: false,
        language: Language::En,
    }
}

fn good_args() -> [Value; 5] {
    [
        json!("dark"),
        json!("large"),
        json!(false),
        json!(false),
        json!("en"),
    ]
}

fn call(a: &[Value; 5]) -> Result<General, AppError> {
    from_args(&a[0], &a[1], &a[2], &a[3], &a[4])
}

fn save(store: &SettingsStore, general: General) -> Result<(), AppError> {
    store.update(|p| p.general = general)
}

/// T12.24·F14: 기본값(시스템·보통·켬·켬·시스템 언어) → 다섯 값 저장 → 다시 켜도 같다. 칸은 파일 `general` 아래,
/// formatVersion 그대로.
#[test]
fn five_values_survive_restart() {
    let tmp = TempDir::new("restart");
    let store = SettingsStore::load(&tmp.0);
    let shown = serde_json::to_value(store.get().general).unwrap();
    let defaults = json!({"theme": "system", "chatFont": "medium", "spellcheck": true,
        "autoUpdate": true, "language": "system"});
    assert_eq!(shown, defaults);
    save(&store, call(&good_args()).unwrap()).unwrap();
    let reloaded = SettingsStore::load(&tmp.0).get().general;
    assert_eq!((store.get().general, reloaded), (changed(), changed()));
    let root: Value = serde_json::from_slice(&fs::read(tmp.file()).unwrap()).unwrap();
    assert_eq!(root["formatVersion"], 2);
    let want = json!({"theme": "dark", "chatFont": "large", "spellcheck": false,
        "autoUpdate": false, "language": "en"});
    assert_eq!(root["general"], want);
}

/// T14.2: 언어 칸 없음 → system, `system`·`ko`·`en` 그대로, 이상한 값 → system(그 칸만, 다른 칸은 파일 값).
#[test]
fn language_is_read_leniently() {
    let others =
        json!({"theme": "dark", "chatFont": "large", "spellcheck": false, "autoUpdate": false});
    let want = |language| General {
        language,
        ..changed()
    };
    assert_eq!(from_value(&others), want(Language::System));
    let cases = [
        (json!("system"), Language::System),
        (json!("ko"), Language::Ko),
        (json!("en"), Language::En),
        (json!("EN"), Language::System),
        (json!("ja"), Language::System),
        (json!(1), Language::System),
        (Value::Null, Language::System),
    ];
    for (value, language) in cases {
        let mut raw = others.clone();
        raw["language"] = value.clone();
        assert_eq!(from_value(&raw), want(language), "{value:?}");
    }
}

/// 일반 항목 저장은 우선순위·쓰지 않음·연결별 모델·사용량 칸을 바꾸지 않는다.
#[test]
fn other_fields_are_kept() {
    let tmp = TempDir::new("keep");
    let raw = json!({"formatVersion": 2, "ai": {
        "order": ["agy", "claude", "codex"], "disabled": ["codex"], "subUsage": false, "usageDisplay": "remaining",
    }});
    fs::write(tmp.file(), raw.to_string()).unwrap();
    let store = SettingsStore::load(&tmp.0);
    let mut want = store.get();
    assert_eq!((want.order[0].as_str(), want.disabled.len()), ("agy", 1));
    save(&store, changed()).unwrap();
    want.general = changed();
    assert_eq!(SettingsStore::load(&tmp.0).get(), want);
}

/// T12.24·T14.8: 자료형이 다른 값·빠진 값(null)·목록 밖은 E_FORMAT(field = 인자 이름), 맞는 값은 그대로.
#[test]
fn args_outside_allowed_values_are_e_format() {
    let good = good_args();
    assert_eq!(call(&good), Ok(changed()));
    let cases = [
        ("theme", "system", [json!("Dark"), json!("auto"), json!(1)]),
        ("chatFont", "medium", [json!("huge"), json!(""), json!(2)]),
        ("spellcheck", "true", [json!("true"), json!(1), json!([])]),
        ("autoUpdate", "true", [json!("false"), json!(0), json!({})]),
        ("language", "system", [json!("ja"), json!("KO"), json!(0)]),
    ];
    for (i, (field, example, bad)) in cases.into_iter().enumerate() {
        let want = AppError::new(ErrorCode::Format, &[("field", field), ("example", example)]);
        for v in bad.into_iter().chain([Value::Null]) {
            let mut args = good.clone();
            args[i] = v;
            assert_eq!(call(&args), Err(want.clone()), "{args:?}");
        }
    }
}

/// T12.24: 저장 실패는 E_SAVE, 메모리는 이전 값.
#[test]
fn write_failure_is_e_save_and_keeps_values() {
    let tmp = TempDir::new("write-fail");
    let dir = tmp.0.join("data");
    fs::create_dir(&dir).unwrap();
    let store = SettingsStore::load(&dir);
    fs::remove_dir_all(&dir).unwrap();
    let err = save(&store, changed()).unwrap_err();
    let want = AppError::new(ErrorCode::Save, &[("path", "settings.json")]);
    assert_eq!(err, want);
    assert_eq!(store.get().general, General::default());
}

/// 창 테마: 시스템 설정은 None(OS 를 따름), 다크·라이트는 그 값.
#[test]
fn theme_maps_to_window_theme() {
    assert_eq!(window_theme(Theme::System), None);
    assert_eq!(window_theme(Theme::Dark), Some(tauri::Theme::Dark));
    assert_eq!(window_theme(Theme::Light), Some(tauri::Theme::Light));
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

/// `settings_get` 응답의 `general` 칸은 저장된 네 값.
#[test]
fn overview_carries_saved_general() {
    let tmp = TempDir::new("overview");
    let store = SettingsStore::load(&tmp.0);
    save(&store, changed()).unwrap();
    let ctx = Ctx {
        store: &store,
        cache: &StatusCache::new(),
        keys: &NoKeys,
        logins: &Logins::default(),
        usage: &UsageCache::new(),
    };
    let shown = serde_json::to_value(build(&ctx, None).unwrap()).unwrap();
    assert_eq!(shown["general"], serde_json::to_value(changed()).unwrap());
}
