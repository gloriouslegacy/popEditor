// settings store 테스트(store.rs 의 `mod tests`). 데이터 폴더는 테스트마다 임시 폴더.
use std::path::PathBuf;

use super::super::{AuthMode, SettingsStore};
use super::*;
use crate::ai::model::Effort;

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-settings-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|&s| s.to_owned()).collect()
}

/// 모델·강도는 기본값(CLI 기본값·낮음, 강도 미지원은 null).
fn prefs(order: &[&str], api_key: &[&str]) -> Prefs {
    let auth = ["agy", "claude", "codex"].map(|id| {
        let mode = if api_key.contains(&id) {
            AuthMode::ApiKey
        } else {
            AuthMode::Account
        };
        (id.to_owned(), mode)
    });
    Prefs {
        order: ids(order),
        auth: auth.into(),
        models: defaults().models,
    }
}

/// T2.2: 우선순위·인증 방식 저장 → 새 Store 로 다시 읽으면 같다.
#[test]
fn saved_prefs_survive_reload() {
    let tmp = TempDir::new("reload");
    let store = SettingsStore::load(&tmp.0);
    assert_eq!(store.get(), prefs(&["claude", "codex", "agy"], &[]));
    assert!(!tmp.0.join(FILE).exists(), "defaults are not saved");
    store.set_order(ids(&["agy", "claude", "codex"])).unwrap();
    store.set_auth("claude", AuthMode::ApiKey).unwrap();
    let expected = prefs(&["agy", "claude", "codex"], &["claude"]);
    assert_eq!(store.get(), expected);
    assert_eq!(SettingsStore::load(&tmp.0).get(), expected);
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    assert!(text.starts_with(r#"{"formatVersion":1,"ai":{"order":["agy","claude","codex"]"#));
}

#[test]
fn normalizes_unknown_duplicate_and_missing_ids() {
    let mut input = prefs(&["x", "codex", "codex", "claude"], &["codex"]);
    input.auth.insert("x".into(), AuthMode::ApiKey);
    input.auth.remove("agy");
    let expected = prefs(&["codex", "claude", "agy"], &["codex"]);
    assert_eq!(normalize(input), expected);

    let tmp = TempDir::new("normalize-file");
    let raw = r#"{"formatVersion":1,"ai":{"order":["agy","zz","agy"],"auth":{"zz":"apiKey"}}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let got = SettingsStore::load(&tmp.0).get();
    assert_eq!(got, prefs(&["agy", "claude", "codex"], &[]));
}

#[test]
fn corrupt_file_is_moved_aside_and_defaults_used() {
    let big = format!(r#"{{"formatVersion":1,"pad":"{}"}}"#, " ".repeat(64 * 1024));
    let cases = [
        ("json", "{not json".to_owned()),
        (
            "version0",
            r#"{"formatVersion":0,"ai":{"order":[],"auth":{}}}"#.to_owned(),
        ),
        ("noversion", r#"{"ai":{"order":[],"auth":{}}}"#.to_owned()),
        (
            "badauth",
            r#"{"formatVersion":1,"ai":{"order":[],"auth":{"claude":"x"}}}"#.to_owned(),
        ),
        ("big", big),
    ];
    for (name, raw) in cases {
        let tmp = TempDir::new(&format!("corrupt-{name}"));
        fs::write(tmp.0.join(FILE), &raw).unwrap();
        let store = SettingsStore::load(&tmp.0);
        assert_eq!(store.get(), defaults(), "{name}");
        assert!(!tmp.0.join(FILE).exists(), "{name}");
        assert_eq!(fs::read_to_string(tmp.0.join(CORRUPT_FILE)).unwrap(), raw);
        store
            .set_order(ids(&["codex"]))
            .expect("saving works after backup");
    }
}

/// 더 새 형식은 손상으로 옮기지 않고, 덮어쓰지 않도록 저장을 거부한다(E_SAVE).
#[test]
fn newer_format_is_read_only_defaults() {
    let tmp = TempDir::new("newer");
    let raw = r#"{"formatVersion":2,"ai":{"providers":[]}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let store = SettingsStore::load(&tmp.0);
    assert_eq!(store.get(), defaults());
    let err = store.set_order(ids(&["agy"])).expect_err("must refuse");
    assert_eq!((&err, err.cause().is_some()), (&save_error(), true));
    assert_eq!(store.get(), defaults());
    assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
}

#[test]
fn write_failure_is_e_save_and_keeps_memory() {
    let tmp = TempDir::new("write-fail");
    let dir = tmp.0.join("data");
    fs::create_dir(&dir).unwrap();
    let store = SettingsStore::load(&dir);
    store.set_order(ids(&["codex"])).unwrap();
    let before = store.get();
    fs::remove_dir_all(&dir).unwrap();
    let err = store
        .set_auth("claude", AuthMode::ApiKey)
        .expect_err("must fail");
    // params 는 데이터 폴더 기준 상대 이름만(절대 경로 없음).
    let expected = AppError::new(ErrorCode::Save, &[("path", "settings.json")]);
    assert_eq!(err, expected);
    assert!(!err.to_string().contains(&*dir.to_string_lossy()), "{err}");
    assert_eq!(err.to_string().split(':').next(), Some("E_SAVE"));
    assert_eq!(store.get(), before);
}

/// 값이 이전과 같으면 쓰지 않는다(폴더를 지워도 실패하지 않음).
#[test]
fn unchanged_value_skips_write() {
    let tmp = TempDir::new("unchanged");
    let dir = tmp.0.join("data");
    fs::create_dir(&dir).unwrap();
    let store = SettingsStore::load(&dir);
    store.set_auth("claude", AuthMode::ApiKey).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    store
        .set_auth("claude", AuthMode::ApiKey)
        .expect("no write");
    store
        .set_order(ids(&["claude", "codex"]))
        .expect("no write");
}

/// 칸 하나 빠진 v1 파일은 손상이 아니라 정규화로 채운다.
#[test]
fn missing_field_is_filled_not_corrupt() {
    let cases = [
        ("noauth", r#"{"formatVersion":1,"ai":{"order":["codex"]}}"#),
        (
            "noorder",
            r#"{"formatVersion":1,"ai":{"auth":{"agy":"apiKey"}}}"#,
        ),
    ];
    let expected = [
        prefs(&["codex", "claude", "agy"], &[]),
        prefs(&["claude", "codex", "agy"], &["agy"]),
    ];
    for ((name, raw), want) in cases.into_iter().zip(expected) {
        let tmp = TempDir::new(&format!("missing-{name}"));
        fs::write(tmp.0.join(FILE), raw).unwrap();
        assert_eq!(SettingsStore::load(&tmp.0).get(), want, "{name}");
        assert!(!tmp.0.join(CORRUPT_FILE).exists(), "{name}");
    }
}

/// 읽을 수 없는 자리(디렉터리) → 기본값, 원본을 지키려고 저장 거부(E_SAVE).
#[test]
fn unreadable_path_is_read_only_defaults() {
    let tmp = TempDir::new("unreadable");
    fs::create_dir(tmp.0.join(FILE)).unwrap();
    let store = SettingsStore::load(&tmp.0);
    assert_eq!(store.get(), defaults());
    let err = store.set_order(ids(&["agy"])).expect_err("must refuse");
    assert_eq!(err, save_error());
    assert!(tmp.0.join(FILE).is_dir());
}

#[test]
fn corrupt_reason_is_capped_on_char_boundary() {
    let Unreadable::Corrupt(reason) = corrupt("가".repeat(300)) else {
        panic!("corrupt");
    };
    assert_eq!(reason.chars().count(), MAX_REASON_CHARS);
}

#[test]
fn invalid_input_is_e_format_and_not_saved() {
    let tmp = TempDir::new("input");
    let store = SettingsStore::load(&tmp.0);
    let long = "a".repeat(33);
    let order_err = AppError::new(
        ErrorCode::Format,
        &[
            ("field", "order"),
            ("example", r#"["claude","codex","agy"]"#),
        ],
    );
    let id_err = AppError::new(ErrorCode::Format, &[("field", "id"), ("example", "claude")]);
    assert_eq!(store.set_order(vec!["claude".into(); 17]), Err(order_err));
    assert_eq!(store.set_order(vec![long.clone()]), Err(id_err.clone()));
    assert_eq!(store.set_auth(&long, AuthMode::ApiKey), Err(id_err.clone()));
    // 모르는 id 는 정규화로 버리지 않고 거부한다(파일을 쓰지 않음).
    assert_eq!(store.set_order(ids(&["agy", "x"])), Err(id_err.clone()));
    assert_eq!(store.set_auth("x", AuthMode::ApiKey), Err(id_err));
    assert!(!tmp.0.join(FILE).exists());
    assert_eq!(store.get(), defaults());
    store
        .set_order(vec!["codex".into(); 16])
        .expect("16 is allowed");
}

/// 파일에는 인증 방식 값 `apiKey` 말고 키 관련 칸·값이 없다.
#[test]
fn file_has_no_key_fields() {
    let tmp = TempDir::new("no-key");
    let store = SettingsStore::load(&tmp.0);
    store.set_auth("claude", AuthMode::ApiKey).unwrap();
    store.set_auth("codex", AuthMode::ApiKey).unwrap();
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap().to_lowercase();
    assert_eq!(text.matches("key").count(), 2, "{text}");
    assert_eq!(text.matches(r#":"apikey""#).count(), 2, "{text}");
    assert!(!text.contains("last4"), "{text}");
}

fn choice(model: Option<&'static str>, effort: Option<Effort>) -> ModelChoice {
    ModelChoice { model, effort }
}

/// T2.9: 모델·강도 저장 → 새 Store 로 다시 읽으면 같다(formatVersion 1 그대로, 강도 미지원은 null).
#[test]
fn saved_model_survives_reload() {
    let tmp = TempDir::new("model-reload");
    let store = SettingsStore::load(&tmp.0);
    let sonnet = Some("claude-sonnet-5-5");
    store.set_model("claude", sonnet, Some("high")).unwrap();
    let want = choice(sonnet, Some(Effort::High));
    assert_eq!(store.get().choice("claude"), want);
    let reloaded = SettingsStore::load(&tmp.0).get();
    assert_eq!((reloaded.choice("claude"), &reloaded), (want, &store.get()));
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    assert!(text.starts_with(r#"{"formatVersion":1,"ai":{"#), "{text}");
    let claude = r#""claude":{"model":"claude-sonnet-5-5","effort":"high"}"#;
    assert!(text.contains(claude), "{text}");
    assert!(
        text.contains(r#""codex":{"model":null,"effort":null}"#),
        "{text}"
    );
}

/// T2.9: 옛 파일(models 칸 없음)은 CLI 기본값·낮음(강도 미지원은 지정 안 함). 손상 아님, 읽기만으로 다시 쓰지 않음.
#[test]
fn old_file_without_models_reads_defaults() {
    let tmp = TempDir::new("model-old");
    let raw = r#"{"formatVersion":1,"ai":{"order":["codex"],"auth":{"codex":"apiKey"}}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let got = SettingsStore::load(&tmp.0).get();
    assert_eq!(got, prefs(&["codex", "claude", "agy"], &["codex"]));
    assert_eq!(got.choice("claude"), choice(None, Some(Effort::Low)));
    assert_eq!(got.choice("codex"), choice(None, None));
    assert_eq!(got.choice("agy"), choice(None, None));
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
    assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
}

/// T2.9: 목록 밖 모델·미지원 강도·모르는 id 칸은 기본으로 읽는다(오류·백업 없음, 다른 칸은 그대로).
#[test]
fn outside_catalog_values_normalize_to_defaults() {
    let tmp = TempDir::new("model-outside");
    let models = r#"{"claude":{"model":"claude-retired","effort":"ultra"},"codex":{"model":"gpt-x","effort":"high"},"zz":{"model":"m"}}"#;
    let raw = format!(r#"{{"formatVersion":1,"ai":{{"order":["agy"],"models":{models}}}}}"#);
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let got = SettingsStore::load(&tmp.0).get();
    assert_eq!(got, prefs(&["agy", "claude", "codex"], &[]));
    assert_eq!(got.choice("claude"), choice(None, Some(Effort::Low)));
    assert_eq!(got.choice("codex"), choice(None, None));
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
}

/// 목록 밖 값은 저장 안 함(E_FORMAT), 쓰기 실패는 E_SAVE·메모리 이전 값.
#[test]
fn set_model_rejects_and_keeps_memory_on_write_failure() {
    let tmp = TempDir::new("model-fail");
    let dir = tmp.0.join("data");
    fs::create_dir(&dir).unwrap();
    let store = SettingsStore::load(&dir);
    let err = store.set_model("claude", Some("claude-x"), Some("low"));
    let model_err = [("field", "model"), ("example", "CLI 기본값")];
    assert_eq!(err, Err(AppError::new(ErrorCode::Format, &model_err)));
    let id_err = AppError::new(ErrorCode::Format, &[("field", "id"), ("example", "claude")]);
    assert_eq!(store.set_model("zz", None, None), Err(id_err));
    assert!(!dir.join(FILE).exists());
    fs::remove_dir_all(&dir).unwrap();
    let err = store.set_model("claude", None, Some("max")).unwrap_err();
    assert_eq!(err, save_error());
    assert_eq!(store.get(), defaults());
}
