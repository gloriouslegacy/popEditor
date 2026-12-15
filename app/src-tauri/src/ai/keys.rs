// keys: API 키 정책(spec F2) — 검증(1~512자·공백 불가)·끝 4자리·자격 증명 저장소 경유 저장/읽기/삭제·redact 등록.
// 키 원문은 오류 params·원인·로그 인자에 넣지 않는다. 키를 담는 타입을 따로 두지 않는다(Debug 로 샐 곳을 없앤다).

use super::conn::{Conn, Group, CONNS};
use crate::error::{AppError, ErrorCode};
/// 저장한 키의 상태: 없음 · 읽을 수 있음 · 잠김.
pub(crate) use crate::platform::CredStatus as KeyState;
use crate::{platform, redact};
use std::sync::OnceLock;

const MAX_CHARS: usize = 512;
const LAST: usize = 4;
/// E_FORMAT 예시는 원문 없이 문구 키(F14, 단일 원천 — auth 코드 검사도 씀). 키 문구의 `{max}` 는 화면이 같은 params 의 `max` 로 채운다.
pub(crate) const KEY_EXAMPLE: &str = "L_EXAMPLE_CHARS_NO_SPACE";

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

/// id 검사(저장소 호출 전, 모든 진입점 공통). 연결 id 7종을 conn 표에서 찾고, 모르는 id 는 E_FORMAT(field=`provider`).
fn conn(id: &str) -> Result<&'static Conn, AppError> {
    CONNS.iter().find(|c| c.id == id).ok_or_else(provider_error)
}

/// 키링 항목 이름(target 의 `popeditor:` 뒤). 키링 항목이 없는 연결(CLI 구독)은 None.
fn name(c: &Conn) -> Option<&'static str> {
    c.key_target.map(|t| t.trim_start_matches("popeditor:"))
}

fn provider_error() -> AppError {
    AppError::new(
        ErrorCode::Format,
        &[("field", "provider"), ("example", "claude")],
    )
}

/// 1~512자(char 수), 공백·제어 문자 불가. 아니면 E_FORMAT(field=`L_FIELD_API_KEY`).
/// 제어 문자(NUL·ESC 등)는 실행 때 env 주입에서 실패하느니 저장 때 거부한다.
pub(crate) fn validate(key: &str) -> Result<(), AppError> {
    let n = key.chars().count();
    if (1..=MAX_CHARS).contains(&n) && !key.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Ok(());
    }
    Err(format_error())
}

/// 키 형식 E_FORMAT(field=`L_FIELD_API_KEY`). settings 명령 경계의 바이트 사전 검사도 같은 오류를 낸다.
pub(crate) fn format_error() -> AppError {
    AppError::new(
        ErrorCode::Format,
        &[
            ("field", "L_FIELD_API_KEY"),
            ("example", KEY_EXAMPLE),
            ("max", &MAX_CHARS.to_string()),
        ],
    )
}

/// 화면용 끝 4자리. 4자 이하면 빈 문자열(끝 4자리 = 원문 전체라 전부 가린다, redact::mask 와 같은 규칙).
pub(crate) fn last4(key: &str) -> String {
    let n = key.chars().count();
    if n <= LAST {
        return String::new();
    }
    key.chars().skip(n - LAST).collect()
}

/// API 키를 저장하고 끝 4자리를 돌려준다. API 키 연결이 아닌 id(구독·OpenRouter 는 로그인이 저장)·
/// 모르는 id 는 E_FORMAT(field=`provider`).
pub(crate) fn save(id: &str, key: &str) -> Result<String, AppError> {
    let c = conn(id)?;
    let (Group::Key, Some(name)) = (c.group, name(c)) else {
        return Err(provider_error());
    };
    validate(key)?;
    platform::cred_write(&target(name), key).map_err(|e| keystore_error("write", id, &e))?;
    // 덮어쓴 이전 키는 등록부에서 빼지 않는다: 이전 키로 띄운 실행의 출력이나 늦게 찍히는 줄에 아직 나올 수 있다.
    redact::register_secret(key);
    log::info!(target: "ai", "api key saved provider={id:?}");
    Ok(last4(key))
}

/// 로그인으로 받은 키(OpenRouter, connect.md V-4)를 저장한다. 로그인 연결(Group::Free)이 아닌 id·모르는 id 는
/// E_FORMAT(field=`provider`), 키가 1~512자 인쇄 가능 ASCII(공백 제외)가 아니면 E_LOGIN 이고 저장하지 않는다.
pub(crate) fn save_login(id: &str, key: &str) -> Result<(), AppError> {
    let c = conn(id)?;
    let (Group::Free, Some(name)) = (c.group, name(c)) else {
        return Err(provider_error());
    };
    if !(1..=MAX_CHARS).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_graphic()) {
        let n = key.len();
        let cause = format!("login key format rejected provider={id:?} len={n}");
        return Err(
            AppError::new(ErrorCode::Login, &[("provider", c.label_key)]).with_cause(cause),
        );
    }
    redact::register_secret(key);
    platform::cred_write(&target(name), key).map_err(|e| keystore_error("write", id, &e))?;
    log::info!(target: "ai", "login key saved provider={id:?}");
    Ok(())
}

/// 저장된 키(내부용: 실행 env 주입·끝 4자리 계산). 없거나 키링 항목이 없는 연결이면 `Ok(None)`,
/// 모르는 id 는 E_FORMAT. 돌려주는 키는 redact 에 등록한다(잠긴 채 시작했다가 나중에 풀린 키도 가려지게).
pub(crate) fn load(id: &str) -> Result<Option<String>, AppError> {
    let Some(name) = name(conn(id)?) else {
        return Ok(None);
    };
    let key = platform::cred_read(&target(name)).map_err(|e| keystore_error("read", id, &e))?;
    if let Some(key) = &key {
        redact::register_secret(key);
    }
    Ok(key)
}

/// 저장된 키의 상태(잠금 해제 창을 띄우지 않음). 키링 항목이 없는 연결이면 `Missing`, 모르는 id 는 E_FORMAT.
pub(crate) fn status(id: &str) -> Result<KeyState, AppError> {
    let Some(name) = name(conn(id)?) else {
        return Ok(KeyState::Missing);
    };
    platform::cred_status(&target(name)).map_err(|e| keystore_error("status", id, &e))
}

/// 키를 지운다. 없거나 키링 항목이 없는 연결이면 `Ok`, 모르는 id 는 E_FORMAT.
/// 지운 키도 등록부에 남긴다(덮어쓰기와 같은 이유).
pub(crate) fn delete(id: &str) -> Result<(), AppError> {
    let Some(name) = name(conn(id)?) else {
        return Ok(());
    };
    platform::cred_delete(&target(name)).map_err(|e| keystore_error("delete", id, &e))?;
    log::info!(target: "ai", "api key deleted provider={id:?}");
    Ok(())
}

/// 저장한 키가 하나라도 잠겼는지(창을 띄우지 않음). 상태 조회 실패는 잠김으로 보지 않는다
/// (뒤따르는 읽기·쓰기·화면 값 만들기가 원인을 남긴다).
pub(crate) fn any_locked() -> bool {
    stored_ids().any(|id| status(id) == Ok(KeyState::Locked))
}

/// 키링 항목을 가진 연결 id(표 순서).
fn stored_ids() -> impl Iterator<Item = &'static str> {
    CONNS
        .iter()
        .filter(|c| c.key_target.is_some())
        .map(|c| c.id)
}

/// 시작 준비: 잠긴 키가 있으면 잠금 해제 창을 띄우고, 저장된 키를 redact 에 등록한다. 실행당 한 번만 하고,
/// 그동안 부른 다른 스레드는 끝날 때까지 기다린다(첫 상태 확인이 창보다 먼저 끝나지 않게).
pub(crate) fn start_once() {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        if let Err(e) = prompt_if_locked(platform::cred_unlock) {
            log::warn!(target: "ai", "key store unlock failed at start, keys stay locked {}", e.for_log());
        }
        register_all();
    });
}

type Ask = fn() -> std::io::Result<bool>;

/// 사용자가 누른 잠금 풀기. 풀리면 저장된 키를 redact 에 등록한다. 거절·시간 초과는 잠긴 채 `Ok`, 그 밖의 실패는 E_KEY_UNLOCK.
pub(crate) fn unlock() -> Result<(), AppError> {
    unlock_with(platform::cred_unlock)
}

fn unlock_with(ask: Ask) -> Result<(), AppError> {
    let open = prompt_if_locked(ask).map_err(|e| {
        AppError::new(ErrorCode::KeyUnlock, &[]).with_cause(e.cause().unwrap_or("-"))
    })?;
    if open {
        register_all();
    }
    Ok(())
}

/// 잠긴 키가 있을 때만 잠금 해제 창(`ask`)을 띄운다. 열려 있으면 true, 거절·시간 초과면 false.
fn prompt_if_locked(ask: Ask) -> Result<bool, AppError> {
    if !any_locked() {
        return Ok(true);
    }
    unlock_answer(ask()).map_err(|e| keystore_error("unlock", "all", &e))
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
    for id in stored_ids() {
        match load(id) {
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
#[path = "keys_tests.rs"]
pub(crate) mod tests;
