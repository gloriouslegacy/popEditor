// keys: API 키 정책(spec F2) — 검증(1~512자·공백 불가)·끝 4자리·자격 증명 저장소 경유 저장/읽기/삭제·redact 등록.
// 키 원문은 오류 params·로그 인자에 넣지 않는다. 키를 담는 타입을 따로 두지 않는다(Debug 로 샐 곳을 없앤다).

use super::PROVIDERS;
use crate::error::{AppError, ErrorCode};
use crate::{platform, redact};

const MAX_CHARS: usize = 512;
const LAST: usize = 4;
/// E_FORMAT 예시는 원문 없이 고정 문구.
const KEY_EXAMPLE: &str = "1~512자, 공백 없이";

fn target(id: &str) -> String {
    format!("popeditor:{id}")
}

/// 1~512자(char 수), 공백 문자 불가. 아니면 E_FORMAT(field=`apiKey`).
pub(crate) fn validate(key: &str) -> Result<(), AppError> {
    let n = key.chars().count();
    if (1..=MAX_CHARS).contains(&n) && !key.chars().any(char::is_whitespace) {
        return Ok(());
    }
    Err(AppError::new(
        ErrorCode::Format,
        &[("field", "apiKey"), ("example", KEY_EXAMPLE)],
    ))
}

/// 화면용 끝 4자리. 4자 이하면 빈 문자열(끝 4자리 = 원문 전체라 전부 가린다, redact::mask 와 같은 규칙).
pub(crate) fn last4(key: &str) -> String {
    let n = key.chars().count();
    if n <= LAST {
        return String::new();
    }
    key.chars().skip(n - LAST).collect()
}

/// 키를 저장하고 끝 4자리를 돌려준다. 키 env 가 없는 제공자(agy)·모르는 id 는 E_FORMAT(field=`provider`).
pub(crate) fn save(id: &str, key: &str) -> Result<String, AppError> {
    let storable = PROVIDERS
        .iter()
        .any(|p| p.spec().id == id && p.spec().key_env.is_some());
    if !storable {
        return Err(AppError::new(
            ErrorCode::Format,
            &[("field", "provider"), ("example", "claude")],
        ));
    }
    validate(key)?;
    platform::cred_write(&target(id), key).map_err(|e| keystore_error("write", id, &e))?;
    // 덮어쓴 이전 키는 등록부에서 빼지 않는다: 이전 키로 띄운 실행의 출력이나 늦게 찍히는 줄에 아직 나올 수 있다.
    redact::register_secret(key);
    log::info!(target: "ai", "api key saved provider={id:?}");
    Ok(last4(key))
}

/// 저장된 키(내부용: 실행 env 주입·끝 4자리 계산). 없으면 `Ok(None)`.
pub(crate) fn load(id: &str) -> Result<Option<String>, AppError> {
    platform::cred_read(&target(id)).map_err(|e| keystore_error("read", id, &e))
}

/// 키를 지운다. 없어도 `Ok`. 지운 키도 등록부에 남긴다(덮어쓰기와 같은 이유).
pub(crate) fn delete(id: &str) -> Result<(), AppError> {
    platform::cred_delete(&target(id)).map_err(|e| keystore_error("delete", id, &e))?;
    log::info!(target: "ai", "api key deleted provider={id:?}");
    Ok(())
}

/// 시작 때 저장된 키를 읽어 redact 등록부에 올린다. 읽기 실패는 `load` 가 WARN 으로 남기고 시작은 계속한다
/// (그 키는 접두 패턴 가림만 받는다).
pub(crate) fn register_all() {
    let mut registered = 0;
    for p in PROVIDERS.iter().filter(|p| p.spec().key_env.is_some()) {
        if let Ok(Some(key)) = load(p.spec().id) {
            redact::register_secret(&key);
            registered += 1;
        }
    }
    log::debug!(target: "ai", "stored api keys registered count={registered}");
}

/// 저장소 실패 → E_KEYSTORE. 로그에는 OS 코드·종류만 남긴다(비밀·OS 문구 없음).
fn keystore_error(op: &str, id: &str, e: &std::io::Error) -> AppError {
    log::warn!(target: "ai", "credential {op} failed provider={id:?} os_code={:?} error_kind={:?}", e.raw_os_error(), e.kind());
    AppError::new(ErrorCode::Keystore, &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// 키를 저장할 수 있는 실제 id 가 claude·codex 둘뿐이라 저장소를 쓰는 테스트는 이 락으로 차례로 돈다.
    static STORE: Mutex<()> = Mutex::new(());

    fn store_lock() -> MutexGuard<'static, ()> {
        STORE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn format_err(field: &str, example: &str) -> AppError {
        AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
    }

    #[test]
    fn rejects_empty_too_long_and_whitespace_without_echoing_key() {
        let long = "a".repeat(MAX_CHARS + 1);
        for key in ["", &long, "sk-a b", "sk-a\tb", "sk-a\u{3000}b", "key\n"] {
            let err = validate(key).expect_err("rejected");
            assert_eq!(err, format_err("apiKey", KEY_EXAMPLE), "{key:?}");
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
    }

    #[test]
    fn save_load_redact_overwrite_delete() {
        let _guard = store_lock();
        let key = "popeditor-keys-test-SENTINEL-9f3a";
        let bad = Err(format_err("apiKey", KEY_EXAMPLE));
        assert_eq!(save("claude", "bad key"), bad);
        assert_eq!(load("claude"), Ok(None));
        assert_eq!(save("claude", key), Ok("9f3a".to_owned()));
        assert_eq!(load("claude"), Ok(Some(key.to_owned())));
        let line = redact::redact_registered(&format!("cli stderr: {key}"));
        assert!(!line.contains(key), "{line}");
        assert!(line.ends_with(&redact::mask(key)), "{line}");
        let next = "popeditor-keys-test-NEXT-77b1";
        assert_eq!(save("claude", next), Ok("77b1".to_owned()));
        assert_eq!(load("claude"), Ok(Some(next.to_owned())));
        assert!(!redact::redact_registered(key).contains(key), "old masked");
        assert_eq!(delete("claude"), Ok(()));
        assert_eq!(load("claude"), Ok(None));
        assert_eq!(delete("claude"), Ok(()), "missing key is Ok");
    }

    #[test]
    fn write_failure_is_keystore_and_not_registered() {
        let _guard = store_lock();
        let key = "popeditor-keys-test-FAIL-c0de";
        platform::cred_fail_next_write("popeditor:codex");
        let keystore = Err(AppError::new(ErrorCode::Keystore, &[]));
        assert_eq!(save("codex", key), keystore);
        assert_eq!(load("codex"), Ok(None));
        assert_eq!(redact::redact_registered(key), key);
    }

    #[test]
    fn register_all_registers_stored_keys() {
        let _guard = store_lock();
        let key = "popeditor-keys-test-BOOT-5e5e";
        platform::cred_write("popeditor:codex", key).expect("write");
        assert_eq!(redact::redact_registered(key), key);
        register_all();
        assert_eq!(redact::redact_registered(key), redact::mask(key));
        delete("codex").expect("delete");
    }
}
