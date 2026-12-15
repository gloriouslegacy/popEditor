// ai auth openrouter: OpenRouter PKCE 로그인 — 인가 주소 열기 → localhost 콜백 → 키 교환 → 키링 저장(spec F12, design/connect.md V-4·V-6).
use super::cli_login::Event;
use super::loopback::{self, Fail, Shape};
use super::pkce::{self, Secret};
use crate::ai::conn::short_name;
use crate::ai::http::auth_keys::{exchange_openrouter, ExchangeFail};
use crate::ai::keys;
use crate::error::{AppError, ErrorCode};
use crate::redact;
use popeditor_core::limits;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const ID: &str = "openrouter";
const AUTH_URL: &str = "https://openrouter.ai/auth";
const OPEN_FAILED: &str = "L_AI_LOGIN_OPEN_FAILED";
const VERIFY_FAILED: &str = "L_AI_LOGIN_VERIFY_FAILED";

/// 로그인 한 번. 끝은 Finished(키 저장됨)·Expired(마감)·Cancelled(취소·state 가 맞는 거절)이고, 그 밖은 저장 없는 오류다.
/// `open_url` 이 돌려준 오류는 그대로 올린다. 마감은 CLI 로그인과 같은 10분(spec F12).
pub(crate) fn login(
    cancel: &AtomicBool,
    open_url: impl FnOnce(&str) -> Result<(), AppError>,
) -> Result<Event, AppError> {
    let wait = Duration::from_secs(limits::get().cli_login_deadline_secs);
    login_with(cancel, open_url, exchange_openrouter, wait)
}

fn login_with(
    cancel: &AtomicBool,
    open_url: impl FnOnce(&str) -> Result<(), AppError>,
    exchange: impl FnOnce(&str, &str, &AtomicBool) -> Result<String, ExchangeFail>,
    wait: Duration,
) -> Result<Event, AppError> {
    let started = Instant::now();
    check_keystore()?;
    let pkce = pkce::pkce().map_err(random_error)?;
    let state = pkce::state().map_err(random_error)?;
    let callback = loopback::bind(Shape::OpenRouter).map_err(callback_error)?;
    if cancel.load(Ordering::SeqCst) {
        return ended(Event::Cancelled, started);
    }
    open_url(&authorize_url(
        callback.redirect_url(),
        &pkce.challenge,
        &state,
    ))?;
    let code = match callback.wait(&state, started + wait, cancel) {
        Ok(code) => code,
        Err(Fail::Expired) => return ended(Event::Expired, started),
        // state 가 맞는 거절은 사용자가 그만둔 것이라 취소처럼 조용히 `로그인 필요`로 돌아간다(spec F12).
        Err(Fail::Denied | Fail::Cancelled) => return ended(Event::Cancelled, started),
        Err(fail) => return Err(callback_error(fail)),
    };
    check_keystore()?;
    let key = match exchange(code.as_str(), pkce.verifier.as_str(), cancel) {
        Ok(key) => key,
        Err(ExchangeFail::Cancelled) => return ended(Event::Cancelled, started),
        Err(fail) => return Err(exchange_error(&fail)),
    };
    redact::register_secret(&key);
    keys::save_login(ID, &key)?;
    ended(Event::Finished, started)
}

/// 키링이 잠겼거나 읽을 수 없으면 브라우저를 열기 전과 교환 직전에 E_KEYSTORE(design/connect.md V-4, 메인 결정 2026-12-15).
/// 교환 전에 막아야 OpenRouter 쪽에 저장 못 한 키가 남지 않는다(code 는 버려 만료).
/// 잠김은 OpenRouter 항목이 없을 때도 알 수 있게 저장된 키 전체로 본다.
fn check_keystore() -> Result<(), AppError> {
    if keys::any_locked() {
        let cause = "key store locked during openrouter login";
        return Err(AppError::new(ErrorCode::Keystore, &[]).with_cause(cause));
    }
    keys::load(ID).map(drop)
}

/// state·challenge 는 base64url 이라 그대로 싣는다. `expiration`·`limit` 는 보내지 않는다(spec F12).
fn authorize_url(callback: &str, challenge: &str, state: &Secret) -> String {
    format!(
        "{AUTH_URL}?callback_url={}&code_challenge={challenge}&code_challenge_method=S256&state={}",
        encode(callback),
        state.as_str()
    )
}

/// 쿼리 값 퍼센트 인코딩(RFC 3986 unreserved 만 그대로).
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn ended(event: Event, started: Instant) -> Result<Event, AppError> {
    let ms = started.elapsed().as_millis();
    log::info!(target: "ai", "openrouter login ended result={event:?} ms={ms}");
    Ok(event)
}

/// 설정 카드 문구는 params `card` 의 문구 키로 보인다(spec F12 예외 칸, 메인 결정 2026-12-10).
fn login_error(card: &str) -> AppError {
    AppError::new(
        ErrorCode::Login,
        &[("provider", short_name(ID)), ("card", card)],
    )
}

fn random_error(e: getrandom::Error) -> AppError {
    login_error(OPEN_FAILED).with_cause(format!("openrouter login random failed error={e}"))
}

/// Bind → `로그인 창을 열지 못했습니다`, Refused·NoCode·Io → `로그인을 확인하지 못했습니다`. 모두 E_LOGIN, 저장 없음.
fn callback_error(fail: Fail) -> AppError {
    let card = match fail {
        Fail::Bind => OPEN_FAILED,
        _ => VERIFY_FAILED,
    };
    login_error(card).with_cause(format!("openrouter login callback failed reason={fail:?}"))
}

/// 400·403·형식 위반·그 밖 상태 → E_LOGIN, 연결 실패 → E_NETWORK, 5xx → E_AI_BUSY. 원인에 코드·verifier·키 없음.
fn exchange_error(fail: &ExchangeFail) -> AppError {
    let error = match fail {
        ExchangeFail::Network { .. } => AppError::new(ErrorCode::Network, &[]),
        ExchangeFail::Busy => AppError::new(ErrorCode::AiBusy, &[("provider", short_name(ID))]),
        _ => login_error(VERIFY_FAILED),
    };
    error.with_cause(format!("openrouter key exchange failed reason={fail:?}"))
}

#[cfg(test)]
#[path = "openrouter_tests.rs"]
mod tests;
