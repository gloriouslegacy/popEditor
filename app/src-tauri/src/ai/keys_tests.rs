// ai keys 테스트(keys.rs 의 `mod tests`): 테스트용 target 접두와 잠김 흉내만 쓴다(실제 사용자 키링 안 씀).
use super::*;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// 저장소를 쓰는 테스트(settings T2.8 포함)는 같은 키링 항목을 다투므로 이 락으로 차례로 돈다.
static STORE: Mutex<()> = Mutex::new(());

pub(crate) fn store_lock() -> MutexGuard<'static, ()> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn format_err(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

fn key_err() -> AppError {
    AppError::new(
        ErrorCode::Format,
        &[
            ("field", "L_FIELD_API_KEY"),
            ("example", "L_EXAMPLE_CHARS_NO_SPACE"),
            ("max", "512"),
        ],
    )
}

/// T14.5: 화면으로 가는 params 에 한글이 없다(문구 키·숫자만).
fn params_have_no_hangul(err: &AppError) {
    let wire = serde_json::to_value(err).expect("serializes");
    let params = wire["params"].to_string();
    let hangul = |c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}');
    assert!(!params.chars().any(hangul), "{params}");
}

#[test]
fn key_and_login_errors_carry_keys_not_korean_text() {
    let format = validate("").expect_err("rejected");
    params_have_no_hangul(&format);
    assert_eq!(format, key_err());
    let _guard = store_lock();
    let login = save_login("openrouter", "sk a").expect_err("rejected");
    params_have_no_hangul(&login);
    assert_eq!(login, login_err());
}

#[test]
fn rejects_empty_too_long_and_whitespace_without_echoing_key() {
    let long = "a".repeat(MAX_CHARS + 1);
    for key in ["", &long, "sk-a b", "sk-a\tb", "sk-a\u{3000}b", "key\n"] {
        let err = validate(key).expect_err("rejected");
        assert_eq!(err, key_err(), "{key:?}");
        let wire = serde_json::to_string(&err).expect("serializes");
        if !key.is_empty() {
            assert!(!format!("{err:?}{wire}").contains(key), "{key:?}");
        }
    }
}

#[test]
fn accepts_512_chars_counted_as_chars() {
    assert_eq!(validate(&"a".repeat(MAX_CHARS)), Ok(()));
    assert_eq!(validate(&"가".repeat(MAX_CHARS)), Ok(()));
    assert_eq!(validate("x"), Ok(()));
}

#[test]
fn last4_shows_tail_and_hides_short_keys() {
    assert_eq!(last4("sk-test-SENTINEL-9f3a"), "9f3a");
    assert_eq!(last4("abcde"), "bcde");
    assert_eq!(last4("키값한글다섯"), "한글다섯");
    assert_eq!(last4("abcd"), "");
    assert_eq!(last4("ab"), "");
}

#[test]
fn provider_without_key_env_or_unknown_is_rejected() {
    let err = format_err("provider", "claude");
    assert_eq!(save("agy", "valid-key-1234"), Err(err.clone()));
    assert_eq!(save("gemini", "valid-key-1234"), Err(err));
    assert_eq!(load("agy"), Ok(None));
    assert_eq!(delete("agy"), Ok(()));
}

#[test]
fn unknown_id_is_rejected_before_touching_store() {
    let err = Err(format_err("provider", "claude"));
    for id in ["x", "", "chatgpt"] {
        let sentinel = format!("popeditor-keys-test-UNKNOWN-{id}-1a2b");
        platform::cred_write(&target(id), &sentinel).expect("write");
        assert_eq!(load(id), err.clone().map(|()| None), "{id:?}");
        assert_eq!(delete(id), err, "{id:?}");
        let left = platform::cred_read(&target(id)).expect("read");
        assert_eq!(left, Some(sentinel), "store untouched {id:?}");
        platform::cred_delete(&target(id)).expect("cleanup");
    }
}

/// 연결 id 는 conn 표의 키링 항목을 쓴다(anthropic·openai = 옛 claude·codex 항목), 저장은 API 키 연결만.
/// 구독 연결 claude·codex 는 키링 항목이 없어 그 항목을 읽지 않는다.
#[test]
fn conn_ids_use_table_targets_and_save_only_api_keys() {
    let _guard = store_lock();
    let key = "popeditor-keys-test-CONN-1d1d";
    assert_eq!(save("anthropic", key), Ok("1d1d".to_owned()));
    let entry = platform::cred_read(&target("claude")).expect("read");
    assert_eq!(entry, Some(key.to_owned()));
    assert_eq!(load("claude"), Ok(None));
    assert_eq!(status("claude"), Ok(KeyState::Missing));
    assert_eq!(save("openai", key), Ok("1d1d".to_owned()));
    assert_eq!(status("openai"), Ok(KeyState::Readable));
    assert_eq!(status("codex"), Ok(KeyState::Missing));
    assert_eq!(save("google", key), Ok("1d1d".to_owned()));
    let google = platform::cred_read(&target("google")).expect("read");
    assert_eq!(google, Some(key.to_owned()));
    let err = Err(format_err("provider", "claude"));
    for id in ["openrouter", "agy", "claude", "codex"] {
        assert_eq!(save(id, key), err.clone(), "{id}");
    }
    for id in ["anthropic", "openai", "google"] {
        delete(id).expect("cleanup");
        assert_eq!(status(id), Ok(KeyState::Missing), "{id}");
    }
    assert_eq!(status("openrouter"), Ok(KeyState::Missing));
}

fn login_err() -> AppError {
    AppError::new(ErrorCode::Login, &[("provider", "L_CONN_OPENROUTER")])
}

#[test]
fn save_login_stores_registers_and_deletes() {
    let _guard = store_lock();
    let key = "popeditor-keys-test-LOGIN-4e4e";
    assert_eq!(save_login("openrouter", key), Ok(()));
    assert_eq!(redact::redact_registered(key), redact::mask(key));
    let entry = platform::cred_read(&target("openrouter")).expect("read");
    assert_eq!(entry, Some(key.to_owned()));
    assert_eq!(status("openrouter"), Ok(KeyState::Readable));
    assert_eq!(load("openrouter"), Ok(Some(key.to_owned())));
    assert_eq!(delete("openrouter"), Ok(()));
    assert_eq!(load("openrouter"), Ok(None));
    assert_eq!(status("openrouter"), Ok(KeyState::Missing));
    assert_eq!(save_login("openrouter", &"a".repeat(MAX_CHARS)), Ok(()));
    delete("openrouter").expect("cleanup");
}

#[test]
fn save_login_rejects_bad_format_as_login_without_storing() {
    let _guard = store_lock();
    let long = "a".repeat(MAX_CHARS + 1);
    for key in ["", &long, "sk-or-가", "sk-\u{7}", "sk-\0", "sk a", "sk\n"] {
        let err = save_login("openrouter", key).expect_err("rejected");
        assert_eq!(err, login_err(), "{key:?}");
        let wire = serde_json::to_string(&err).expect("serializes");
        if !key.is_empty() {
            let shown = format!("{err:?}{wire}{}", err.cause().unwrap_or(""));
            assert!(!shown.contains(key), "{key:?}");
        }
        assert_eq!(load("openrouter"), Ok(None), "{key:?}");
    }
}

#[test]
fn save_login_only_for_login_conns() {
    let _guard = store_lock();
    let key = "popeditor-keys-test-NOTLOGIN-5f5f";
    let err = Err(format_err("provider", "claude"));
    let others = CONNS.iter().map(|c| c.id).filter(|id| *id != "openrouter");
    for id in others.chain(["x", ""]) {
        assert_eq!(save_login(id, key), err.clone(), "{id:?}");
    }
    for name in ["claude", "codex", "google"] {
        let entry = platform::cred_read(&target(name)).expect("read");
        assert_eq!(entry, None, "{name}");
    }
}

/// 키링 사용 가능 확인은 `load("openrouter")` 로 한다: 저장한 키가 잠겼으면 E_KEYSTORE(원인 PermissionDenied).
/// 키링 없음(NotFound)도 읽기 실패라 같은 번역을 탄다. 잠겼어도 항목이 없으면 잠김을 알 수 없어 `Ok(None)` 이다.
#[test]
fn load_tells_keystore_failure_for_openrouter() {
    let _guard = store_lock();
    platform::cred_test_lock(true);
    assert_eq!(load("openrouter"), Ok(None), "locked but no entry");
    assert!(platform::cred_unlock().expect("unlock"));
    save_login("openrouter", "popeditor-keys-test-LOCKED-6a6a").expect("saved");
    platform::cred_test_lock(true);
    let err = load("openrouter").expect_err("locked");
    assert!(platform::cred_unlock().expect("unlock"));
    delete("openrouter").expect("cleanup");
    assert_eq!(err, AppError::new(ErrorCode::Keystore, &[]));
    let cause = err.cause().expect("cause");
    assert!(cause.contains("credential read failed"), "{cause}");
    assert!(cause.contains("PermissionDenied"), "{cause}");
    let absent = keystore_error("read", "openrouter", &std::io::ErrorKind::NotFound.into());
    assert_eq!(absent, AppError::new(ErrorCode::Keystore, &[]));
}

#[test]
fn rejects_control_chars_without_echoing_key() {
    for key in ["sk-a\0b", "sk-a\u{1b}b", "sk-a\u{7}b"] {
        let err = validate(key).expect_err("rejected");
        assert_eq!(err, key_err(), "{key:?}");
        let wire = serde_json::to_string(&err).expect("serializes");
        assert!(!format!("{err:?}{wire}").contains(key), "{key:?}");
    }
}

#[test]
fn test_target_never_uses_real_prefix() {
    let t = target("claude");
    assert!(t.starts_with("popeditor-test-"), "{t}");
    assert!(t.ends_with(":claude"), "{t}");
    assert_eq!(t, target("claude"), "stable within process");
}

#[test]
fn save_load_redact_overwrite_delete() {
    let _guard = store_lock();
    let key = "popeditor-keys-test-SENTINEL-9f3a";
    let bad = Err(key_err());
    assert_eq!(save("anthropic", "bad key"), bad);
    assert_eq!(load("anthropic"), Ok(None));
    assert_eq!(save("anthropic", key), Ok("9f3a".to_owned()));
    assert_eq!(load("anthropic"), Ok(Some(key.to_owned())));
    let line = redact::redact_registered(&format!("cli stderr: {key}"));
    assert!(!line.contains(key), "{line}");
    assert!(line.ends_with(&redact::mask(key)), "{line}");
    let next = "popeditor-keys-test-NEXT-77b1";
    assert_eq!(save("anthropic", next), Ok("77b1".to_owned()));
    assert_eq!(load("anthropic"), Ok(Some(next.to_owned())));
    assert!(!redact::redact_registered(key).contains(key), "old masked");
    assert_eq!(delete("anthropic"), Ok(()));
    assert_eq!(load("anthropic"), Ok(None));
    assert_eq!(delete("anthropic"), Ok(()), "missing key is Ok");
}

#[test]
fn status_tells_missing_readable_locked() {
    let _guard = store_lock();
    assert_eq!(status("anthropic"), Ok(KeyState::Missing));
    save("anthropic", "popeditor-keys-test-STATUS-4d4d").expect("saved");
    assert_eq!(status("anthropic"), Ok(KeyState::Readable));
    platform::cred_test_lock(true);
    assert_eq!(status("anthropic"), Ok(KeyState::Locked));
    assert_eq!(status("openai"), Ok(KeyState::Missing));
    assert_eq!(status("agy"), Ok(KeyState::Missing));
    assert_eq!(status("x"), Err(format_err("provider", "claude")));
    assert!(platform::cred_unlock().expect("unlock"));
    delete("anthropic").expect("cleanup");
}

#[test]
fn write_failure_is_keystore_and_not_registered() {
    let _guard = store_lock();
    let key = "popeditor-keys-test-FAIL-c0de";
    platform::cred_fail_next_write(&target("codex"));
    let keystore = Err(AppError::new(ErrorCode::Keystore, &[]));
    let err = save("openai", key);
    assert_eq!(err, keystore);
    let err = err.expect_err("failed");
    assert_eq!(err.level(), log::Level::Error);
    let cause = err.cause().expect("cause");
    assert!(!cause.contains(key), "{cause}");
    assert!(cause.contains("credential write failed"), "{cause}");
    assert_eq!(load("openai"), Ok(None));
    assert_eq!(redact::redact_registered(key), key);
}

#[test]
fn register_all_registers_stored_keys() {
    let _guard = store_lock();
    let key = "popeditor-keys-test-BOOT-5e5e";
    platform::cred_write(&target("codex"), key).expect("write");
    assert_eq!(redact::redact_registered(key), key);
    register_all();
    assert_eq!(redact::redact_registered(key), redact::mask(key));
    delete("openai").expect("delete");
}

#[test]
fn load_registers_key_for_masking() {
    let _guard = store_lock();
    let key = "popeditor-keys-test-LOAD-6b6b";
    platform::cred_write(&target("claude"), key).expect("write");
    assert_eq!(load("anthropic"), Ok(Some(key.to_owned())));
    assert_eq!(redact::redact_registered(key), redact::mask(key));
    delete("anthropic").expect("delete");
}

/// 시작 때 잠긴 키가 있으면 창을 띄우고 등록한다. 다시 불러도 창은 또 뜨지 않는다.
/// `start_once` 는 프로세스당 한 번이라 부르는 테스트는 이것 하나뿐이어야 한다.
#[test]
fn start_once_prompts_once_then_registers() {
    let _guard = store_lock();
    let key = "popeditor-keys-test-START-8a8a";
    platform::cred_write(&target("codex"), key).expect("write");
    platform::cred_test_lock(true);
    start_once();
    assert_eq!(status("openai"), Ok(KeyState::Readable), "window accepted");
    assert_eq!(redact::redact_registered(key), redact::mask(key));
    platform::cred_test_lock(true);
    start_once();
    assert_eq!(status("openai"), Ok(KeyState::Locked), "no second window");
    assert_eq!(unlock(), Ok(()));
    delete("openai").expect("delete");
}

/// 저장한 키가 없으면 잠긴 저장소라도 창을 띄우지 않는다(떴으면 잠김이 풀려 새 키가 Readable 로 보인다).
#[test]
fn unlock_without_stored_key_shows_no_window() {
    let _guard = store_lock();
    platform::cred_test_lock(true);
    assert_eq!(unlock(), Ok(()));
    let key = "popeditor-keys-test-NOWIN-2f2f";
    std::thread::spawn(move || platform::cred_write(&target("claude"), key))
        .join()
        .expect("join")
        .expect("write from unlocked thread");
    assert_eq!(status("anthropic"), Ok(KeyState::Locked));
    assert_eq!(unlock(), Ok(()));
    delete("anthropic").expect("delete");
}

#[test]
fn permission_denied_is_refusal_and_other_errors_stay() {
    use std::io::ErrorKind::{NotFound, PermissionDenied, TimedOut};
    assert!(!unlock_answer(Err(PermissionDenied.into())).expect("refused"));
    for kind in [NotFound, TimedOut] {
        let err = unlock_answer(Err(kind.into())).expect_err("error");
        assert_eq!(err.kind(), kind);
    }
}

/// 잠금 풀기 오류만 E_KEY_UNLOCK(원인 유지), 창을 닫거나 거절하면 오류 없이 잠긴 채다.
#[test]
fn unlock_failure_is_key_unlock_and_refusal_is_ok() {
    use std::io::ErrorKind::{PermissionDenied, TimedOut};
    let _guard = store_lock();
    save("anthropic", "popeditor-keys-test-UNLOCK-3c3c").expect("saved");
    platform::cred_test_lock(true);
    let err = unlock_with(|| Err(TimedOut.into())).expect_err("failed");
    let refused = [
        unlock_with(|| Ok(false)),
        unlock_with(|| Err(PermissionDenied.into())),
    ];
    let left = status("anthropic");
    assert_eq!(unlock(), Ok(()));
    delete("anthropic").expect("cleanup");
    let text = "E_KEY_UNLOCK: 잠금을 풀지 못했습니다. 잠시 뒤 다시 시도하세요";
    assert_eq!(err.to_string(), text);
    let cause = err.cause().expect("cause");
    assert!(cause.contains("credential unlock failed"), "{cause}");
    assert!(cause.contains("TimedOut"), "{cause}");
    assert_eq!(refused, [Ok(()), Ok(())]);
    assert_eq!(left, Ok(KeyState::Locked));
}
