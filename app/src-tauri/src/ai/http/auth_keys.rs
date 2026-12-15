// ai http auth_keys: OpenRouter PKCE 키 교환(spec F12) POST 한 번. 보낼 곳은 `URL` 하나뿐이고 재시도하지 않는다.
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use popeditor_core::limits;
use reqwest::Method;
use serde_json::{json, Value};

use super::classify::HttpFail;
use super::client::{self, Request, Timing};
use crate::ai::conn::CONNS;

const URL: &str = "https://openrouter.ai/api/v1/auth/keys";
const USER_AGENT: &str = concat!("popEditor/", env!("CARGO_PKG_VERSION"));
const KEY_MAX_CHARS: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ai) enum ExchangeFail {
    /// 400·403: 코드·verifier 거부(spec F12 → E_LOGIN, 저장 없음).
    Refused,
    /// 연결 실패·도중 끊김·마감 초과. cause 는 로그 전용(URL·본문·헤더 없음).
    Network {
        cause: String,
    },
    /// 5xx.
    Busy,
    /// 그 밖 상태 코드(따라가지 않은 redirect 포함).
    Status(u16),
    /// 64KiB 초과·JSON 아님·`key` 없음·키 형식 위반.
    BadResponse,
    Cancelled,
}

/// 받은 키 원문을 돌려준다. 키의 redact 등록·저장은 호출자 몫이다.
pub(in crate::ai) fn exchange_openrouter(
    code: &str,
    verifier: &str,
    cancel: &AtomicBool,
) -> Result<String, ExchangeFail> {
    let deadline = Duration::from_secs(limits::get().auth_exchange_deadline_secs);
    exchange_at(URL, code, verifier, cancel, deadline)
}

fn exchange_at(
    url: &str,
    code: &str,
    verifier: &str,
    cancel: &AtomicBool,
    deadline: Duration,
) -> Result<String, ExchangeFail> {
    let body = json!({ "code": code, "code_verifier": verifier, "code_challenge_method": "S256" })
        .to_string();
    let headers = [
        ("User-Agent", USER_AGENT.to_owned()),
        ("Accept", "application/json".to_owned()),
        ("Content-Type", "application/json".to_owned()),
    ];
    let req = Request {
        conn: (CONNS.iter().find(|c| c.id == "openrouter"))
            .expect("openrouter is in the conn table"),
        method: Method::POST,
        url,
        headers: &headers,
        body: Some(body.as_bytes()),
        limit: limits::get().auth_exchange_max_bytes,
        deadline,
        cancel,
        timing: Timing::PROD,
    };
    let reply = client::once(&req, URL).map_err(|fail| match fail {
        HttpFail::Cancelled => ExchangeFail::Cancelled,
        HttpFail::TooLarge => ExchangeFail::BadResponse,
        HttpFail::Timeout => ExchangeFail::Network {
            cause: "deadline exceeded".to_owned(),
        },
        HttpFail::Network { cause } => ExchangeFail::Network { cause },
        // `once` 는 상태를 분류하지 않으므로 남는 것은 Blocked 뿐이다.
        _ => ExchangeFail::Network {
            cause: "address not allowed".to_owned(),
        },
    })?;
    match reply.status {
        200..=299 => key_of(&reply.body).ok_or(ExchangeFail::BadResponse),
        400 | 403 => Err(ExchangeFail::Refused),
        500..=599 => Err(ExchangeFail::Busy),
        status => Err(ExchangeFail::Status(status)),
    }
}

/// `key` 문자열이 1~512자 보이는 ASCII(공백·제어 문자 없음)일 때만.
fn key_of(body: &[u8]) -> Option<String> {
    let root: Value = serde_json::from_slice(body).ok()?;
    let key = root.get("key")?.as_str()?;
    let ok = (1..=KEY_MAX_CHARS).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic());
    ok.then(|| key.to_owned())
}

#[cfg(test)]
#[path = "auth_keys_tests.rs"]
mod tests;
