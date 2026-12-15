// ai http classify: 실패 분류(순수, connect.md V-5). 네트워크는 client.rs 만.
use reqwest::header::HeaderMap;
use serde_json::Value;

use crate::redact;

const DETAIL_MAX_CHARS: usize = 500;
pub(super) const UNKNOWN_DETAIL: &str = "L_AI_UNKNOWN_DETAIL";

/// 실패 분류. E_ 코드는 run.rs 원인 변환이 정한다.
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

/// 첫 비지 않은 줄 → 등록부 키·키 패턴 가림 → 500자. 비면 `UNKNOWN_DETAIL`(키 `L_AI_UNKNOWN_DETAIL`). `{`·`[` 로 시작하는
/// 본문은 JSON 으로 보고 4방언 공통 `error.message` 만 쓰며, 없거나 JSON 으로 읽히지 않으면(8KiB 잘림 등) 원문 대신 `UNKNOWN_DETAIL`.
fn first_line(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let json = (text.trim_start().starts_with(['{', '[']))
        .then(|| serde_json::from_str::<Value>(&text).ok());
    let source = match &json {
        Some(v) => (v.as_ref())
            .and_then(|v| v["error"]["message"].as_str())
            .unwrap_or_default(),
        None => &text,
    };
    match source.lines().map(str::trim).find(|l| !l.is_empty()) {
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
