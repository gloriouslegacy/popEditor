// ai http auth_tokens: ChatGPT 로그인(spec F12) 송신 둘 — 인가 코드 → 토큰 교환 POST, JWKS GET.
// 보낼 곳은 정확한 주소 둘뿐이고 재시도하지 않는다.
use std::fmt;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use popeditor_core::limits;
use reqwest::Method;
use serde_json::Value;

use super::classify::HttpFail;
use super::client::{self, Request, Timing};
use crate::ai::conn::{Conn, CONNS};

const TOKEN_URL: &str = "https://auth.openai.com/api/accounts/oauth/token";
const JWKS_URL: &str = "https://auth.openai.com/.well-known/jwks.json";
/// 갱신 요청([실측])과 같게 교환에도 보낸다. 교환에 필요한지는 [추정 — P30 실측].
const RESOURCE: &str = "https://api.openai.com/v1";
const USER_AGENT: &str = concat!("popEditor/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ai) enum TokenFail {
    /// 400·401·403: 코드·verifier·client id 거부(spec F12 → E_LOGIN, 저장 없음).
    /// JWKS 조회의 4xx 도 포함(호출자는 E_LOGIN).
    Refused,
    /// 연결 실패·도중 끊김·마감 초과. cause 는 로그 전용(URL·본문·헤더 없음).
    Network {
        cause: String,
    },
    /// 5xx.
    Busy,
    /// 그 밖 상태 코드(따라가지 않은 redirect 포함).
    Status(u16),
    /// 상한 초과·JSON 아님·필수 칸 없음·형식 위반.
    BadResponse,
    Cancelled,
}

/// 받은 토큰 원문. 토큰의 redact 등록·저장은 호출자 몫이다.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::ai) struct TokenSet {
    pub access_token: String,
    pub refresh_token: String,
    pub id_token: String,
    pub expires_in: u64,
}

impl fmt::Debug for TokenSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TokenSet(..)")
    }
}

/// 인가 코드를 토큰으로 바꾼다. code·verifier 는 호출자가 먼저 redact 에 등록한다.
pub(in crate::ai) fn exchange_chatgpt(
    code: &str,
    verifier: &str,
    redirect_uri: &str,
    client_id: &str,
    cancel: &AtomicBool,
) -> Result<TokenSet, TokenFail> {
    let deadline = Duration::from_secs(limits::get().auth_exchange_deadline_secs);
    let grant = [code, verifier, redirect_uri, client_id];
    exchange_at(TOKEN_URL, grant, cancel, deadline)
}

/// JWKS 본문 바이트를 그대로 돌려준다(파싱·검증은 ai/auth/jwt).
pub(in crate::ai) fn fetch_openai_jwks(cancel: &AtomicBool) -> Result<Vec<u8>, TokenFail> {
    let deadline = Duration::from_secs(limits::get().auth_exchange_deadline_secs);
    jwks_at(JWKS_URL, cancel, deadline)
}

/// `grant` = [code, verifier, redirect_uri, client_id].
fn exchange_at(
    url: &str,
    grant: [&str; 4],
    cancel: &AtomicBool,
    deadline: Duration,
) -> Result<TokenSet, TokenFail> {
    let [code, verifier, redirect_uri, client_id] = grant;
    let body = form(&[
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("client_id", client_id),
        ("code_verifier", verifier),
        ("resource", RESOURCE),
    ]);
    let headers = [
        ("User-Agent", USER_AGENT.to_owned()),
        ("Accept", "application/json".to_owned()),
        (
            "Content-Type",
            "application/x-www-form-urlencoded".to_owned(),
        ),
    ];
    let req = Request {
        conn: chatgpt(),
        method: Method::POST,
        url,
        headers: &headers,
        body: Some(body.as_bytes()),
        limit: limits::get().auth_exchange_max_bytes,
        deadline,
        cancel,
        timing: Timing::PROD,
    };
    let reply = send(&req, TOKEN_URL)?;
    tokens_of(&reply).ok_or(TokenFail::BadResponse)
}

fn jwks_at(url: &str, cancel: &AtomicBool, deadline: Duration) -> Result<Vec<u8>, TokenFail> {
    let headers = [
        ("User-Agent", USER_AGENT.to_owned()),
        ("Accept", "application/json".to_owned()),
    ];
    let req = Request {
        conn: chatgpt(),
        method: Method::GET,
        url,
        headers: &headers,
        body: None,
        limit: limits::get().jwks_max_bytes,
        deadline,
        cancel,
        timing: Timing::PROD,
    };
    send(&req, JWKS_URL)
}

fn chatgpt() -> &'static Conn {
    (CONNS.iter().find(|c| c.id == "chatgpt")).expect("chatgpt is in the conn table")
}

/// 한 번 보내고 성공 본문을 돌려준다. 실패는 상태·원인별로 TokenFail 로 바꾼다.
fn send(req: &Request, only: &str) -> Result<Vec<u8>, TokenFail> {
    let reply = client::once(req, only).map_err(|fail| match fail {
        HttpFail::Cancelled => TokenFail::Cancelled,
        HttpFail::TooLarge => TokenFail::BadResponse,
        HttpFail::Timeout => TokenFail::Network {
            cause: "deadline exceeded".to_owned(),
        },
        HttpFail::Network { cause } => TokenFail::Network { cause },
        // `once` 는 상태를 분류하지 않으므로 남는 것은 Blocked 뿐이다.
        _ => TokenFail::Network {
            cause: "address not allowed".to_owned(),
        },
    })?;
    match reply.status {
        200..=299 => Ok(reply.body),
        400 | 401 | 403 => Err(TokenFail::Refused),
        500..=599 => Err(TokenFail::Busy),
        status => Err(TokenFail::Status(status)),
    }
}

/// 토큰은 1~`oauthTokenMaxBytes` 보이는 ASCII, `expires_in` 은 1~`oauthExpiresMaxSecs` 정수일 때만.
fn tokens_of(body: &[u8]) -> Option<TokenSet> {
    let lim = limits::get();
    let root: Value = serde_json::from_slice(body).ok()?;
    let token = |name: &str| {
        let t = root.get(name)?.as_str()?;
        let ok = (1..=lim.oauth_token_max_bytes).contains(&t.len())
            && t.bytes().all(|b| b.is_ascii_graphic());
        ok.then(|| t.to_owned())
    };
    let expires = root.get("expires_in")?.as_u64();
    Some(TokenSet {
        access_token: token("access_token")?,
        refresh_token: token("refresh_token")?,
        id_token: token("id_token")?,
        expires_in: expires.filter(|s| (1..=lim.oauth_expires_max_secs).contains(s))?,
    })
}

/// `application/x-www-form-urlencoded`: 비예약 문자(RFC 3986) 밖은 모두 `%XX`.
fn form(pairs: &[(&str, &str)]) -> String {
    let enc = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    char::from(b).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    let fields: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect();
    fields.join("&")
}

#[cfg(test)]
#[path = "auth_tokens_tests.rs"]
mod tests;
