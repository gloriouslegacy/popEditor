// ai http usage: 사용량 조회(spec F13) GET 한 번. 보낼 수 있는 곳은 `Target` 의 주소 둘뿐이고 재시도하지 않는다.
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use chrono::{DateTime, Utc};
use popeditor_core::limits;
use reqwest::Method;

use super::classify::HttpFail;
use super::client::{self, Request, Timing};
use crate::ai::conn::CONNS;

const USER_AGENT: &str = concat!("popEditor/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ai) enum Target {
    Codex,
    OpenRouter,
}

impl Target {
    fn conn_id(self) -> &'static str {
        match self {
            Target::Codex => "codex",
            Target::OpenRouter => "openrouter",
        }
    }

    /// `chatgpt.com` 은 생성 호출이 갈 수 없게 conn 표의 허용 호스트에 넣지 않는다(connect.md V-1).
    fn url(self) -> &'static str {
        match self {
            Target::Codex => "https://chatgpt.com/backend-api/wham/usage",
            Target::OpenRouter => "https://openrouter.ai/api/v1/key",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ai) enum UsageFail {
    /// 401·403.
    Refused,
    /// 429. `Retry-After` 초(상한 없음), 없거나 못 읽으면 None.
    Limited(Option<u64>),
    Timeout,
    Cancelled,
    TooLarge,
    /// 연결하지 못했거나 도중에 끊김. cause 는 로그 전용(URL·본문·헤더 없음).
    Connect {
        cause: String,
    },
    /// 그 밖 상태 코드(따라가지 않은 redirect 포함).
    Status(u16),
}

/// 성공 본문을 돌려준다. `auth` 는 인증·계정 헤더로, 값은 호출자가 먼저 redact 에 등록한다.
pub(in crate::ai) fn get(
    target: Target,
    auth: &[(&'static str, String)],
    cancel: &AtomicBool,
) -> Result<Vec<u8>, UsageFail> {
    let deadline = Duration::from_secs(limits::get().usage_http_deadline_secs);
    get_at(target, target.url(), auth, cancel, deadline)
}

fn get_at(
    target: Target,
    url: &str,
    auth: &[(&'static str, String)],
    cancel: &AtomicBool,
    deadline: Duration,
) -> Result<Vec<u8>, UsageFail> {
    let mut headers = auth.to_vec();
    headers.push(("User-Agent", USER_AGENT.to_owned()));
    headers.push(("Accept", "application/json".to_owned()));
    let id = target.conn_id();
    let req = Request {
        conn: (CONNS.iter().find(|c| c.id == id)).expect("usage target is in the conn table"),
        method: Method::GET,
        url,
        headers: &headers,
        body: None,
        limit: limits::get().usage_output_max_bytes,
        deadline,
        cancel,
        timing: Timing::PROD,
    };
    let reply = client::once(&req, target.url()).map_err(|fail| match fail {
        HttpFail::Timeout => UsageFail::Timeout,
        HttpFail::Cancelled => UsageFail::Cancelled,
        HttpFail::TooLarge => UsageFail::TooLarge,
        HttpFail::Network { cause } => UsageFail::Connect { cause },
        // `once` 는 상태를 분류하지 않으므로 남는 것은 Blocked 뿐이다.
        _ => UsageFail::Connect {
            cause: "address not allowed".to_owned(),
        },
    })?;
    match reply.status {
        200..=299 => Ok(reply.body),
        401 | 403 => Err(UsageFail::Refused),
        429 => {
            let value = reply.retry_after.as_ref().and_then(|v| v.to_str().ok());
            Err(UsageFail::Limited(
                value.and_then(|v| retry_after_secs(v, Utc::now())),
            ))
        }
        status => Err(UsageFail::Status(status)),
    }
}

/// 초 또는 HTTP 날짜(`now` 와의 차이, 지났으면 0). 그 밖은 None.
fn retry_after_secs(value: &str, now: DateTime<Utc>) -> Option<u64> {
    let value = value.trim();
    value.parse().ok().or_else(|| {
        let at = DateTime::parse_from_rfc2822(value).ok()?;
        Some(u64::try_from((at.to_utc() - now).num_seconds()).unwrap_or(0))
    })
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
