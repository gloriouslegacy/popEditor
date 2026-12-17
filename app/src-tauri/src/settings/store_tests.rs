// settings store 테스트(store.rs 의 `mod tests`). 데이터 폴더는 테스트마다 임시 폴더.
use std::path::PathBuf;

use serde_json::json;

use super::super::general::{ChatFont, Theme};
use super::super::SettingsStore;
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

/// 기본값에서 disabled 만 바꾼 값.
fn prefs(disabled: &[&str]) -> Prefs {
    Prefs {
        disabled: ids(disabled),
        ..defaults()
    }
}

fn load(dir: &Path) -> Prefs {
    SettingsStore::load(dir).get()
}

fn has_order(dir: &Path) -> bool {
    fs::read_to_string(dir.join(FILE))
        .unwrap()
        .contains("order")
}

/// T2.2·T12.25: 쓰지 않음·연결별 모델 저장 → 새 Store 로 다시 읽으면 같다.
/// 읽기만으로는 파일을 쓰지 않는다.
#[test]
fn saved_prefs_survive_reload() {
    let tmp = TempDir::new("reload");
    let store = SettingsStore::load(&tmp.0);
    assert_eq!(store.get(), defaults());
    assert!(!tmp.0.join(FILE).exists(), "defaults are not saved");
    store.update(|p| p.disabled = ids(&["codex"])).unwrap();
    let haiku = Some("claude-haiku-5-5");
    store.set_model("claude", haiku, Some("medium")).unwrap();
    let saved = store.get();
    assert_eq!(saved.choice("claude"), choice(haiku, Some(Effort::Medium)));
    let reloaded = SettingsStore::load(&tmp.0).get();
    assert_eq!(reloaded, saved);
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    let head = r#"{"formatVersion":2,"ai":{"disabled":["codex"]"#;
    assert!(text.starts_with(head), "{text}");
    SettingsStore::load(&tmp.0);
    assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), text);
}

/// F12(2026-12-15): 옛 v2 파일의 chatgpt(order·disabled·models·ai.chatgpt)는 읽을 때 버리고(손상·재쓰기 없음),
/// 다음 저장 파일에 남지 않는다. formatVersion 은 2 그대로.
#[test]
fn old_v2_chatgpt_fields_are_dropped_on_read_and_save() {
    let tmp = TempDir::new("v2-chatgpt");
    let raw = r#"{"formatVersion":2,"ai":{"order":["claude","chatgpt","codex","agy"],"disabled":["chatgpt","agy"],"models":{"chatgpt":{"model":"gpt-x","effort":"high"}},"chatgpt":{"clientId":"app_client","hostId":"urn:uuid:00000000-0000-4000-8000-000000000000","noticeSeen":true}}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let store = SettingsStore::load(&tmp.0);
    let got = store.get();
    assert_eq!(got, prefs(&["agy"]));
    assert!(!got.models.contains_key("chatgpt"), "{got:?}");
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
    assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
    store
        .update(|p| p.default_ai = Some("codex".to_owned()))
        .expect("saved");
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    assert!(text.starts_with(r#"{"formatVersion":2,"#), "{text}");
    let gone = ["chatgpt", "clientId", "hostId", "noticeSeen"];
    assert!(gone.iter().all(|w| !text.contains(w)), "{text}");
    assert!(text.contains(r#""disabled":["agy"]"#), "{text}");
}

/// v2 읽기도 관용: 모르는 연결 id 버림·중복은 첫 번째만(손상 아님).
#[test]
fn normalizes_unknown_and_duplicate_ids() {
    assert_eq!(normalize(prefs(&["agy", "agy", "zz"])), prefs(&["agy"]));

    let tmp = TempDir::new("normalize-file");
    let raw = r#"{"formatVersion":2,"ai":{"disabled":"codex","models":{"zz":{"model":"m"}}}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    assert_eq!(load(&tmp.0), defaults());
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
}

/// T22.5: 옛 `ai.order` 칸은 값이 무엇이든 읽을 때 버린다(오류·손상·재쓰기 없음, 구독 순서는 고정 기본),
/// 다음 저장 파일에 `order` 가 없다. formatVersion 은 2 그대로.
#[test]
fn old_order_field_is_dropped_on_read_and_save() {
    let orders = [
        json!(["agy", "codex", "claude"]),
        json!(["agy", "zz", "agy", 3]),
        json!("codex"),
        json!({"agy": 1}),
        json!(null),
        json!(7),
    ];
    for (i, order) in orders.into_iter().enumerate() {
        let tmp = TempDir::new(&format!("old-order-{i}"));
        let raw =
            json!({"formatVersion": 2, "ai": {"order": order, "disabled": ["agy"]}}).to_string();
        fs::write(tmp.0.join(FILE), &raw).unwrap();
        let store = SettingsStore::load(&tmp.0);
        assert_eq!(store.get(), prefs(&["agy"]), "{raw}");
        assert!(!tmp.0.join(CORRUPT_FILE).exists(), "{raw}");
        assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
        store.set_default(Some("claude")).expect("saved");
        let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
        assert!(text.starts_with(r#"{"formatVersion":2,"#), "{text}");
        assert!(!has_order(&tmp.0), "{text}");
        assert_eq!(load(&tmp.0), store.get(), "{raw}");
    }
}

#[test]
fn corrupt_file_is_moved_aside_and_defaults_used() {
    let big = format!(r#"{{"formatVersion":2,"pad":"{}"}}"#, " ".repeat(64 * 1024));
    let cases = [
        ("json", "{not json".to_owned()),
        (
            "version0",
            r#"{"formatVersion":0,"ai":{"order":[],"auth":{}}}"#.to_owned(),
        ),
        ("noversion", r#"{"ai":{"order":[],"auth":{}}}"#.to_owned()),
        ("notobject", "[2]".to_owned()),
        ("big", big),
    ];
    for (name, raw) in cases {
        let tmp = TempDir::new(&format!("corrupt-{name}"));
        fs::write(tmp.0.join(FILE), &raw).unwrap();
        let store = SettingsStore::load(&tmp.0);
        assert_eq!(store.get(), lost_defaults(), "{name}");
        assert!(!tmp.0.join(FILE).exists(), "{name}");
        assert_eq!(fs::read_to_string(tmp.0.join(CORRUPT_FILE)).unwrap(), raw);
        store
            .update(|p| p.disabled = ids(&["codex"]))
            .expect("saving works after backup");
    }
}

/// 더 새 형식(3 이상)은 손상으로 옮기지 않고, 덮어쓰지 않도록 저장을 거부한다(E_SAVE).
#[test]
fn newer_format_is_read_only_defaults() {
    let tmp = TempDir::new("newer");
    let raw = r#"{"formatVersion":3,"ai":{"providers":[]}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let store = SettingsStore::load(&tmp.0);
    let before = store.get();
    assert_eq!(before, lost_defaults());
    let err = store
        .update(|p| p.disabled = ids(&["agy"]))
        .expect_err("must refuse");
    assert_eq!((&err, err.cause().is_some()), (&save_error(), true));
    assert_eq!(store.get(), before);
    assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
}

#[test]
fn write_failure_is_e_save_and_keeps_memory() {
    let tmp = TempDir::new("write-fail");
    let dir = tmp.0.join("data");
    fs::create_dir(&dir).unwrap();
    let store = SettingsStore::load(&dir);
    store.update(|p| p.disabled = ids(&["codex"])).unwrap();
    let before = store.get();
    fs::remove_dir_all(&dir).unwrap();
    let err = store
        .update(|p| p.disabled = ids(&["agy"]))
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
    store
        .update(|p| p.disabled = ids(&["codex", "claude"]))
        .unwrap();
    fs::remove_dir_all(&dir).unwrap();
    store
        .update(|p| p.disabled = ids(&["codex", "claude"]))
        .expect("no write");
    store
        .update(|p| p.disabled = ids(&["codex", "claude", "zz", "codex"]))
        .expect("no write");
}

/// 칸이 빠졌거나 자료형이 다른 v2 파일은 손상이 아니라 정규화로 채운다.
#[test]
fn missing_field_is_filled_not_corrupt() {
    let cases = [
        ("noai", r#"{"formatVersion":2}"#),
        ("dis", r#"{"formatVersion":2,"ai":{"disabled":["agy"]}}"#),
        ("aistring", r#"{"formatVersion":2,"ai":"x","general":[]}"#),
    ];
    let expected = [defaults(), prefs(&["agy"]), lost_defaults()];
    for ((name, raw), want) in cases.into_iter().zip(expected) {
        let tmp = TempDir::new(&format!("missing-{name}"));
        fs::write(tmp.0.join(FILE), raw).unwrap();
        assert_eq!(load(&tmp.0), want, "{name}");
        assert!(!tmp.0.join(CORRUPT_FILE).exists(), "{name}");
    }
}

/// 읽을 수 없는 자리(디렉터리) → 기본값, 원본을 지키려고 저장 거부(E_SAVE).
#[test]
fn unreadable_path_is_read_only_defaults() {
    let tmp = TempDir::new("unreadable");
    fs::create_dir(tmp.0.join(FILE)).unwrap();
    let store = SettingsStore::load(&tmp.0);
    assert_eq!(store.get(), lost_defaults());
    let err = store
        .update(|p| p.disabled = ids(&["agy"]))
        .expect_err("must refuse");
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

/// v2 파일에는 인증 방식 칸도 키 관련 칸·값도 없다.
#[test]
fn file_has_no_auth_or_key_fields() {
    let tmp = TempDir::new("no-key");
    let store = SettingsStore::load(&tmp.0);
    store.update(|p| p.disabled = ids(&["codex"])).unwrap();
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap().to_lowercase();
    assert!(!text.contains("key") && !text.contains("auth"), "{text}");
    assert!(!text.contains("last4"), "{text}");
}

/// 옛 v2 파일의 ai.auth 는 무시한다: 오류·손상 없이 나머지 칸은 그대로, 다음 저장 파일에 auth 가 없다.
#[test]
fn old_v2_auth_field_is_ignored_and_dropped_on_save() {
    let tmp = TempDir::new("v2-auth");
    let raw = r#"{"formatVersion":2,"ai":{"disabled":["agy"],"auth":{"claude":"apiKey"}}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let store = SettingsStore::load(&tmp.0);
    assert_eq!(store.get(), prefs(&["agy"]));
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
    store
        .update(|p| p.default_ai = Some("codex".to_owned()))
        .expect("saved");
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    assert!(!text.contains("auth"), "{text}");
    assert!(text.contains(r#""disabled":["agy"]"#), "{text}");
}

fn choice(model: Option<&'static str>, effort: Option<Effort>) -> ModelChoice {
    ModelChoice { model, effort }
}

/// T2.9: 모델·강도 저장 → 새 Store 로 다시 읽으면 같다(강도 미지원은 null, 연결마다 한 칸).
#[test]
fn saved_model_survives_reload() {
    let tmp = TempDir::new("model-reload");
    let store = SettingsStore::load(&tmp.0);
    let opus = Some("claude-opus-5-5");
    store.set_model("claude", opus, Some("xhigh")).unwrap();
    let want = choice(opus, Some(Effort::Xhigh));
    assert_eq!(store.get().choice("claude"), want);
    let reloaded = SettingsStore::load(&tmp.0).get();
    assert_eq!((reloaded.choice("claude"), &reloaded), (want, &store.get()));
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    assert!(text.starts_with(r#"{"formatVersion":2,"ai":{"#), "{text}");
    let claude = r#""claude":{"model":"claude-opus-5-5","effort":"xhigh"}"#;
    assert!(text.contains(claude), "{text}");
    for id in ["agy", "openrouter"] {
        let null = format!(r#""{id}":{{"model":null,"effort":null}}"#);
        assert!(text.contains(&null), "{text}");
    }
    let anthropic = r#""anthropic":{"model":null,"effort":"low"}"#;
    assert!(text.contains(anthropic), "{text}");
}

/// T2.9·T18.1: 옛 파일(models 칸 없음)은 기본값(claude 는 Sonnet·높음, codex 는 Luna·보통, 강도 미지원은 지정 안 함). 손상 아님, 읽기만으로 다시 쓰지 않음.
#[test]
fn old_file_without_models_reads_defaults() {
    let tmp = TempDir::new("model-old");
    let raw = r#"{"formatVersion":1,"ai":{"order":["codex"],"auth":{"codex":"apiKey"}}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let got = SettingsStore::load(&tmp.0).get();
    assert_eq!(got, defaults());
    let sonnet = choice(Some("claude-sonnet-5-5"), Some(Effort::High));
    assert_eq!(got.choice("claude"), sonnet);
    let codex = choice(Some("gpt-6-luna"), Some(Effort::Medium));
    assert_eq!(got.choice("codex"), codex);
    assert_eq!(got.choice("agy"), choice(None, None));
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
    assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
}

/// T2.9: 목록 밖 모델·미지원 강도·모르는 id 칸은 기본으로 읽는다(오류·백업 없음, 다른 칸은 그대로).
#[test]
fn outside_catalog_values_normalize_to_defaults() {
    let tmp = TempDir::new("model-outside");
    let models = r#"{"claude":{"model":"claude-retired","effort":"ultra"},"codex":{"model":"gpt-x","effort":"ultra"},"zz":{"model":"m"}}"#;
    let raw = format!(r#"{{"formatVersion":2,"ai":{{"order":["agy"],"models":{models}}}}}"#);
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let got = SettingsStore::load(&tmp.0).get();
    assert_eq!(got, defaults());
    let sonnet = choice(Some("claude-sonnet-5-5"), Some(Effort::High));
    assert_eq!(got.choice("claude"), sonnet);
    let codex = choice(Some("gpt-6-luna"), Some(Effort::Medium));
    assert_eq!(got.choice("codex"), codex);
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
    let model_err = [("field", "model"), ("example", "L_AI_MODEL_DEFAULT")];
    assert_eq!(err, Err(AppError::new(ErrorCode::Format, &model_err)));
    let id_err = AppError::new(ErrorCode::Format, &[("field", "id"), ("example", "claude")]);
    assert_eq!(store.set_model("zz", None, None), Err(id_err));
    assert!(!dir.join(FILE).exists());
    fs::remove_dir_all(&dir).unwrap();
    let err = store
        .set_model("claude", Some("claude-opus-5-5"), Some("max"))
        .unwrap_err();
    assert_eq!(err, save_error());
    assert_eq!(store.get(), defaults());
}

/// T22.5: v1 → v2 는 order 를 옮기지 않는다(이상한 order 값도 오류 없이 버림), auth 버림·CLI 모델만 유지.
#[test]
fn v1_to_v2_drops_order_and_auth_keeps_cli_models() {
    let m = json!({"model": "claude-opus-5-5", "effort": "max"});
    let v1 = json!({"formatVersion": 1, "ai": {
        "order": ["codex", "claude", "agy"],
        "auth": {"claude": "apiKey", "codex": "token", "agy": "account", "zz": 5},
        "models": {"claude": m, "codex": {"model": null}, "anthropic": m},
    }});
    let (v2, unknown) = migrate::v1_to_v2(&v1);
    let want = json!({"formatVersion": 2, "ai": {
        "models": {"claude": m, "codex": {"model": null}},
    }});
    assert_eq!((v2, unknown), (want, ids(&["codex", "zz"])));
    for order in [json!(["agy", 1, "codex"]), json!("agy"), json!({"a": 1})] {
        let v2 = migrate::v1_to_v2(&json!({"ai": {"order": order}})).0;
        assert_eq!(v2["ai"], json!({"models": {}}), "{order}");
    }
}

/// T22.5(T12.23 대체): v1 파일의 order 는 버리고 구독 순서는 고정 기본(ChatGPT 끼우지 않음),
/// 첫 저장 파일에 order·chatgpt 가 없다.
#[test]
fn v1_file_drops_order_without_chatgpt() {
    let tmp = TempDir::new("v1-no-chatgpt");
    let raw = r#"{"formatVersion":1,"ai":{"order":["agy","codex","claude"]}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let store = SettingsStore::load(&tmp.0);
    assert_eq!(store.get(), defaults());
    store.update(|p| p.disabled = ids(&["agy"])).unwrap();
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    assert!(!text.contains("chatgpt") && !has_order(&tmp.0), "{text}");
}

/// T12.9: v1 파일 → order·auth 버림(모르는 값도 그 칸만)·CLI 모델 유지.
/// 읽기는 다시 쓰지 않고, 첫 저장 때 v1 원본을 `.bak` 으로 남긴 뒤 formatVersion 2 로 쓴다.
#[test]
fn v1_file_migrates_and_first_save_keeps_bak() {
    let tmp = TempDir::new("v1-migrate");
    let raw = r#"{"formatVersion":1,"ai":{"order":["codex","claude","agy"],"auth":{"claude":"apiKey","codex":"token"},"models":{"claude":{"model":"claude-sonnet-5-5","effort":"high"}}}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let store = SettingsStore::load(&tmp.0);
    let got = store.get();
    let sonnet = choice(Some("claude-sonnet-5-5"), Some(Effort::High));
    assert_eq!(got.choice("claude"), sonnet);
    assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
    assert!(!tmp.0.join(BAK_FILE).exists() && !tmp.0.join(CORRUPT_FILE).exists());

    store.update(|p| p.disabled = ids(&["agy"])).unwrap();
    assert_eq!(fs::read_to_string(tmp.0.join(BAK_FILE)).unwrap(), raw);
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    let v2 = text.starts_with(r#"{"formatVersion":2,"#) && !text.contains("auth");
    assert!(v2 && !has_order(&tmp.0), "{text}");
    assert_eq!(SettingsStore::load(&tmp.0).get(), store.get());
    // 다음 저장은 .bak 을 다시 쓰지 않는다.
    fs::remove_file(tmp.0.join(BAK_FILE)).unwrap();
    store.update(|p| p.disabled = ids(&["codex"])).unwrap();
    assert!(!tmp.0.join(BAK_FILE).exists());
}

/// `.bak` 을 못 쓰면 v2 도 쓰지 않는다(E_SAVE, v1 원본·메모리 그대로).
#[test]
fn bak_failure_keeps_v1_file() {
    let tmp = TempDir::new("v1-bak-fail");
    let raw = r#"{"formatVersion":1,"ai":{"order":["agy"]}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    fs::create_dir(tmp.0.join(BAK_FILE)).unwrap();
    fs::write(tmp.0.join(BAK_FILE).join("x"), "").unwrap();
    let store = SettingsStore::load(&tmp.0);
    let before = store.get();
    let err = store
        .update(|p| p.disabled = ids(&["codex"]))
        .expect_err("bak fails");
    assert_eq!((&err, err.cause().is_some()), (&save_error(), true));
    assert_eq!(store.get(), before);
    assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
}

/// T12.24: 일반 항목 기본값(시스템 설정·보통·맞춤법 켬·자동 업데이트 켬) → 저장 → 다시 읽으면 같다.
#[test]
fn general_defaults_and_save() {
    let tmp = TempDir::new("general");
    let store = SettingsStore::load(&tmp.0);
    let d = store.get().general;
    let want = (Theme::System, ChatFont::Medium, true, true);
    assert_eq!((d.theme, d.chat_font, d.spellcheck, d.auto_update), want);
    let changed = General {
        theme: Theme::Light,
        chat_font: ChatFont::Large,
        spellcheck: false,
        auto_update: false,
        ..General::default()
    };
    store.update(|p| p.general = changed.clone()).unwrap();
    assert_eq!(SettingsStore::load(&tmp.0).get().general, changed);
    let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
    let general = r#"{"theme":"light","chatFont":"large","spellcheck":false,"autoUpdate":false,"language":"system"}}"#;
    assert!(text.ends_with(&format!(r#""general":{general}"#)), "{text}");
}

/// T12.24: general 의 모르는 값은 그 칸만 기본값(다른 칸 유지, 손상 아님).
#[test]
fn general_unknown_value_defaults_only_that_field() {
    let tmp = TempDir::new("general-unknown");
    let raw = r#"{"formatVersion":2,"general":{"theme":"neon","chatFont":"small","spellcheck":"yes","autoUpdate":false}}"#;
    fs::write(tmp.0.join(FILE), raw).unwrap();
    let g = SettingsStore::load(&tmp.0).get().general;
    let want = (Theme::System, ChatFont::Small, true, false);
    assert_eq!((g.theme, g.chat_font, g.spellcheck, g.auto_update), want);
    assert!(!tmp.0.join(CORRUPT_FILE).exists());
}
