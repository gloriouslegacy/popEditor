// ai http classify: 실패 분류와 E_ 코드 매핑(순수, connect.md V-5 상태 → 코드 표). 네트워크는 client.rs 만.
use reqwest::header::HeaderMap;

use crate::ai::conn::{Conn, Group};
use crate::error::{self, AppError, ErrorCode};
use crate::redact;

const DETAIL_MAX_CHARS: usize = 500;
pub(super) const UNKNOWN_DETAIL: &str = "알 수 없는 오류";

/// 실패 분류. E_ 코드는 연결 묶음을 아는 `app_error` 가 정한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum HttpFail {
    Auth,
    Limit,
    Busy,
    /// DNS·연결(10초 포함)·TLS·프록시·본문 도중 끊김. cause 는 로그 전용(URL 없음).
    Network {
        cause: String,
    },
    /// 그 밖 상태: 본문 첫 줄 500자, 가림.
    Other {
        detail: String,
    },
    Timeout,
    Cancelled,
    TooLarge,
    /// 허용 목록 밖 호스트·스킴.
    Blocked,
}

/// 분류 + 연결 → 화면 오류. 인증 거부는 키 연결이면 E_KEY, 로그인 연결(ChatGPT·OpenRouter)이면 E_LOGIN.
pub(super) fn app_error(fail: &HttpFail, conn: &Conn) -> AppError {
    let provider = ("provider", error::text(conn.label_key));
    match fail {
        HttpFail::Auth if conn.group == Group::Key => AppError::new(ErrorCode::Key, &[provider]),
        HttpFail::Auth => AppError::new(ErrorCode::Login, &[provider]),
        HttpFail::Limit => AppError::new(ErrorCode::Limit, &[provider]),
        HttpFail::Busy => AppError::new(ErrorCode::AiBusy, &[provider]),
        HttpFail::Network { cause } => AppError::new(ErrorCode::Network, &[]).with_cause(cause),
        HttpFail::Blocked => AppError::new(ErrorCode::Network, &[]).with_cause("host not allowed"),
        HttpFail::Other { detail } => {
            AppError::new(ErrorCode::Cli, &[provider, ("detail", detail)])
        }
        HttpFail::Timeout => AppError::new(ErrorCode::Timeout, &[provider]),
        HttpFail::TooLarge => AppError::new(ErrorCode::BadResponse, &[provider])
            .with_cause("response body over limit"),
        HttpFail::Cancelled => AppError::new(ErrorCode::Cancelled, &[]),
    }
}

/// 성공(2xx)이 아닌 상태의 분류. 본문은 첫 줄에만 쓴다.
pub(super) fn classify(status: u16, body: &[u8]) -> HttpFail {
    match status {
        401 | 403 => HttpFail::Auth,
        429 => HttpFail::Limit,
        500..=599 => HttpFail::Busy,
        _ => HttpFail::Other {
            detail: first_line(body),
        },
    }
}

/// 첫 비지 않은 줄 → 등록부 키·키 패턴 가림 → 500자. 비면 `알 수 없는 오류`.
fn first_line(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    match text.lines().map(str::trim).find(|l| !l.is_empty()) {
        Some(line) => redact::redact_registered(line)
            .chars()
            .take(DETAIL_MAX_CHARS)
            .collect(),
        None => UNKNOWN_DETAIL.to_owned(),
    }
}

/// 응답 request-id 앞 8자(영숫자·`_`·`-` 만, 로그 주입 방지).
pub(super) fn request_id(headers: &HeaderMap) -> String {
    ["request-id", "x-request-id"]
        .iter()
        .find_map(|name| headers.get(*name)?.to_str().ok())
        .map_or_else(
            || "-".to_owned(),
            |v| {
                v.chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .take(8)
                    .collect()
            },
        )
}
