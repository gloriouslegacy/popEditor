// keys: API 키 정책(spec F2) — 검증(1~512자·공백 불가)·끝 4자리·자격 증명 저장소 경유 저장/읽기/삭제·redact 등록.
// 키 원문은 오류 params·원인·로그 인자에 넣지 않는다. 키를 담는 타입을 따로 두지 않는다(Debug 로 샐 곳을 없앤다).

use super::PROVIDERS;
use crate::error::{AppError, ErrorCode};
/// 저장한 키의 상태: 없음 · 읽을 수 있음 · 잠김.
pub(crate) use crate::platform::CredStatus as KeyState;
use crate::{platform, redact};
use std::sync::OnceLock;

const MAX_CHARS: usize = 512;
const LAST: usize = 4;
/// E_FORMAT 예시는 원문 없이 고정 문구.
const KEY_EXAMPLE: &str = "1~512자, 공백 없이";

/// 자격 증명 target 조립은 여기 한 곳. 테스트 빌드는 프로세스마다 다른 접두를 써서 Windows 실제 사용자 키
/// (`popeditor:claude` 등)를 덮거나 지우지 않는다. `cfg(test)` 는 OS 분기가 아니라 허용(CLAUDE.md `#[cfg]` 금지는 OS 분기).
#[cfg(not(test))]
fn target(id: &str) -> String {
    format!("popeditor:{id}")
}

#[cfg(test)]
fn target(id: &str) -> String {
    static PREFIX: OnceLock<String> = OnceLock::new();
    let prefix =
        PREFIX.get_or_init(|| format!("popeditor-test-{:016x}", getrandom::u64().expect("random")));
    format!("{prefix}:{id}")
}

/// id 검사(저장소 호출 전, save·load·delete 공통). 모르는 id 는 E_FORMAT(field=`provider`),
/// 키 env 가 없는 제공자(agy)는 `Ok(false)`, 키를 저장할 수 있으면 `Ok(true)`.
fn storable(id: &str) -> Result<bool, AppError> {
    match PROVIDERS.iter().find(|p| p.spec().id == id) {
        Some(p) => Ok(p.spec().key_env.is_some()),
        None => Err(provider_error()),
    }
}

fn provider_error() -> AppError {
    AppError::new(
        ErrorCode::Format,
        &[("field", "provider"), ("example", "claude")],
    )
}

/// 1~512자(char 수), 공백·제어 문자 불가. 아니면 E_FORMAT(field=`apiKey`).
/// 제어 문자(NUL·ESC 등)는 실행 때 env 주입에서 실패하느니 저장 때 거부한다.
pub(crate) fn validate(key: &str) -> Result<(), AppError> {
    let n = key.chars().count();
    if (1..=MAX_CHARS).contains(&n) && !key.chars().any(|c| c.is_whitespace() || c.is_control()) {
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
    if !storable(id)? {
        return Err(provider_error());
    }
    validate(key)?;
    platform::cred_write(&target(id), key).map_err(|e| keystore_error("write", id, &e))?;
    // 덮어쓴 이전 키는 등록부에서 빼지 않는다: 이전 키로 띄운 실행의 출력이나 늦게 찍히는 줄에 아직 나올 수 있다.
    redact::register_secret(key);
    log::info!(target: "ai", "api key saved provider={id:?}");
    Ok(last4(key))
}

/// 저장된 키(내부용: 실행 env 주입·끝 4자리 계산). 없거나 키 env 가 없는 제공자면 `Ok(None)`,
/// 모르는 id 는 E_FORMAT. 돌려주는 키는 redact 에 등록한다(잠긴 채 시작했다가 나중에 풀린 키도 가려지게).
pub(crate) fn load(id: &str) -> Result<Option<String>, AppError> {
    if !storable(id)? {
        return Ok(None);
    }
    let key = platform::cred_read(&target(id)).map_err(|e| keystore_error("read", id, &e))?;
    if let Some(key) = &key {
        redact::register_secret(key);
    }
    Ok(key)
}

/// 저장된 키의 상태(잠금 해제 창을 띄우지 않음). 키 env 가 없는 제공자면 `Missing`, 모르는 id 는 E_FORMAT.
pub(crate) fn status(id: &str) -> Result<KeyState, AppError> {
    if !storable(id)? {
        return Ok(KeyState::Missing);
    }
    platform::cred_status(&target(id)).map_err(|e| keystore_error("status", id, &e))
}

/// 키를 지운다. 없거나 키 env 가 없는 제공자면 `Ok`, 모르는 id 는 E_FORMAT.
/// 지운 키도 등록부에 남긴다(덮어쓰기와 같은 이유).
pub(crate) fn delete(id: &str) -> Result<(), AppError> {
    if !storable(id)? {
        return Ok(());
    }
    platform::cred_delete(&target(id)).map_err(|e| keystore_error("delete", id, &e))?;
    log::info!(target: "ai", "api key deleted provider={id:?}");
    Ok(())
}

/// 저장한 키가 하나라도 잠겼는지(창을 띄우지 않음). 상태 조회 실패는 잠김으로 보지 않는다
/// (뒤따르는 읽기·쓰기·화면 값 만들기가 원인을 남긴다).
pub(crate) fn any_locked() -> bool {
    PROVIDERS
        .iter()
        .any(|p| status(p.spec().id) == Ok(KeyState::Locked))
}

/// 시작 준비: 잠긴 키가 있으면 잠금 해제 창을 띄우고, 저장된 키를 redact 에 등록한다. 실행당 한 번만 하고,
/// 그동안 부른 다른 스레드는 끝날 때까지 기다린다(첫 상태 확인이 창보다 먼저 끝나지 않게).
pub(crate) fn start_once() {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        if let Err(e) = prompt_if_locked() {
            log::warn!(target: "ai", "key store unlock failed at start, keys stay locked {}", e.for_log());
        }
        register_all();
    });
}

/// 사용자가 누른 잠금 풀기. 풀리면 저장된 키를 redact 에 등록한다. 거절·시간 초과는 잠긴 채 `Ok`.
pub(crate) fn unlock() -> Result<(), AppError> {
    if prompt_if_locked()? {
        register_all();
    }
    Ok(())
}

/// 잠긴 키가 있을 때만 잠금 해제 창을 띄운다. 열려 있으면 true, 거절·시간 초과면 false.
fn prompt_if_locked() -> Result<bool, AppError> {
    if !any_locked() {
        return Ok(true);
    }
    unlock_answer(platform::cred_unlock()).map_err(|e| keystore_error("unlock", "all", &e))
}

/// PermissionDenied(풀기 요청 자체가 잠김으로 거부됨)는 사용자가 거절한 것과 같다.
fn unlock_answer(result: std::io::Result<bool>) -> std::io::Result<bool> {
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Ok(false),
        other => other,
    }
}

/// 저장된 키를 모두 읽어 redact 등록부에 올린다(등록은 `load`). 오류를 반환하지 않는 경로라 읽기 실패는 여기서
/// 원인과 함께 WARN 한 줄로 남기고 계속한다(그 키는 접두 패턴 가림만 받는다).
fn register_all() {
    let mut registered = 0;
    let mut failed = Vec::new();
    for p in PROVIDERS.iter().filter(|p| p.spec().key_env.is_some()) {
        match load(p.spec().id) {
            Ok(Some(_)) => registered += 1,
            Ok(None) => {}
            Err(e) => failed.push(e.for_log().to_string()),
        }
    }
    if !failed.is_empty() {
        log::warn!(target: "ai", "stored api key unreadable, prefix masking only {}", failed.join(" "));
    }
    log::debug!(target: "ai", "stored api keys registered count={registered}");
}

/// 저장소 실패 → E_KEYSTORE. 원인에는 OS 코드·종류만 싣는다(비밀·OS 문구 없음, 로그는 종단이 남김).
fn keystore_error(op: &str, id: &str, e: &std::io::Error) -> AppError {
    AppError::new(ErrorCode::Keystore, &[]).with_cause(format!(
        "credential {op} failed provider={id:?} os_code={:?} error_kind={:?}",
        e.raw_os_error(),
        e.kind()
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// 키를 저장할 수 있는 실제 id 가 claude·codex 둘뿐이라 저장소를 쓰는 테스트(settings T2.8 포함)는 이 락으로 차례로 돈다.
    static STORE: Mutex<()> = Mutex::new(());

    pub(crate) fn store_lock() -> MutexGuard<'static, ()> {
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
        assert_eq!(delete("agy"), Ok(()));
    }

    #[test]
    fn unknown_id_is_rejected_before_touching_store() {
        let err = Err(format_err("provider", "claude"));
        for id in ["x", ""] {
            let sentinel = format!("popeditor-keys-test-UNKNOWN-{id}-1a2b");
            platform::cred_write(&target(id), &sentinel).expect("write");
            assert_eq!(load(id), err.clone().map(|()| None), "{id:?}");
            assert_eq!(delete(id), err, "{id:?}");
            let left = platform::cred_read(&target(id)).expect("read");
            assert_eq!(left, Some(sentinel), "store untouched {id:?}");
            platform::cred_delete(&target(id)).expect("cleanup");
        }
    }

    #[test]
    fn rejects_control_chars_without_echoing_key() {
        for key in ["sk-a\0b", "sk-a\u{1b}b", "sk-a\u{7}b"] {
            let err = validate(key).expect_err("rejected");
            assert_eq!(err, format_err("apiKey", KEY_EXAMPLE), "{key:?}");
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
    fn status_tells_missing_readable_locked() {
        let _guard = store_lock();
        assert_eq!(status("claude"), Ok(KeyState::Missing));
        save("claude", "popeditor-keys-test-STATUS-4d4d").expect("saved");
        assert_eq!(status("claude"), Ok(KeyState::Readable));
        platform::cred_test_lock(true);
        assert_eq!(status("claude"), Ok(KeyState::Locked));
        assert_eq!(status("codex"), Ok(KeyState::Missing));
        assert_eq!(status("agy"), Ok(KeyState::Missing));
        assert_eq!(status("x"), Err(format_err("provider", "claude")));
        assert!(platform::cred_unlock().expect("unlock"));
        delete("claude").expect("cleanup");
    }

    #[test]
    fn write_failure_is_keystore_and_not_registered() {
        let _guard = store_lock();
        let key = "popeditor-keys-test-FAIL-c0de";
        platform::cred_fail_next_write(&target("codex"));
        let keystore = Err(AppError::new(ErrorCode::Keystore, &[]));
        let err = save("codex", key);
        assert_eq!(err, keystore);
        let err = err.expect_err("failed");
        assert_eq!(err.level(), log::Level::Error);
        let cause = err.cause().expect("cause");
        assert!(!cause.contains(key), "{cause}");
        assert!(cause.contains("credential write failed"), "{cause}");
        assert_eq!(load("codex"), Ok(None));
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
        delete("codex").expect("delete");
    }

    #[test]
    fn load_registers_key_for_masking() {
        let _guard = store_lock();
        let key = "popeditor-keys-test-LOAD-6b6b";
        platform::cred_write(&target("claude"), key).expect("write");
        assert_eq!(load("claude"), Ok(Some(key.to_owned())));
        assert_eq!(redact::redact_registered(key), redact::mask(key));
        delete("claude").expect("delete");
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
        assert_eq!(status("codex"), Ok(KeyState::Readable), "window accepted");
        assert_eq!(redact::redact_registered(key), redact::mask(key));
        platform::cred_test_lock(true);
        start_once();
        assert_eq!(status("codex"), Ok(KeyState::Locked), "no second window");
        assert_eq!(unlock(), Ok(()));
        delete("codex").expect("delete");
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
        assert_eq!(status("claude"), Ok(KeyState::Locked));
        assert_eq!(unlock(), Ok(()));
        delete("claude").expect("delete");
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
}
