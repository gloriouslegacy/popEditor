// ai http models: 회사별 모델 목록 GET 한 번(connect.md V-9) → 원문 ID 목록.
// 다음 페이지는 따라가지 않는다. 계열 접두·문자 규칙 거르기와 등록은 호출자 몫이다.
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use popeditor_core::limits;
use reqwest::Method;
use serde_json::Value;

use super::classify::HttpFail;
use super::client::{self, Request, Timing};
use super::{anthropic, gemini, openai};
use crate::ai::conn::Conn;

const USER_AGENT: &str = concat!("popEditor/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ai) enum ModelsFail {
    /// 목록 조회 방언이 없는 연결. 요청 0회.
    Unsupported,
    /// 401·403.
    Refused,
    /// 429(client 재시도 뒤).
    Limited,
    /// 5xx.
    Busy,
    Timeout,
    Cancelled,
    /// 응답 바이트 상한 초과.
    TooLarge,
    /// 목록 개수 상한 초과(자르지 않는다).
    TooMany,
    /// JSON 이 아니거나 목록 모양이 다름. 사유는 로그 전용 고정 문구.
    Format(&'static str),
    /// 연결 실패·허용 목록 밖. cause 는 로그 전용(URL·키 없음).
    Connect {
        cause: String,
    },
    /// 그 밖 상태(따라가지 않은 redirect 포함). 본문은 버린다.
    Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialect {
    Anthropic,
    OpenAi,
    Google,
    OpenRouter,
}

impl Dialect {
    fn of(id: &str) -> Option<Self> {
        match id {
            "anthropic" => Some(Self::Anthropic),
            "openai" => Some(Self::OpenAi),
            "google" => Some(Self::Google),
            "openrouter" => Some(Self::OpenRouter),
            _ => None,
        }
    }

    /// 한 번에 가장 많이 받는 크기를 쿼리로 적는다(회사 문서의 최댓값 [추정]).
    fn url(self) -> &'static str {
        match self {
            Self::Anthropic => "https://api.anthropic.com/v1/models?limit=1000",
            Self::OpenAi => "https://api.openai.com/v1/models",
            Self::Google => "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000",
            Self::OpenRouter => "https://openrouter.ai/api/v1/models",
        }
    }
}

/// 원문 ID 목록(응답 순서). 키는 호출자가 먼저 redact 에 등록한다. openrouter 는 공개 목록이라 키를 보내지 않는다.
pub(in crate::ai) fn fetch(
    conn: &'static Conn,
    key: &str,
    cancel: &AtomicBool,
) -> Result<Vec<String>, ModelsFail> {
    let deadline = Duration::from_secs(limits::get().model_list_deadline_secs);
    fetch_at(conn, None, key, cancel, Timing::PROD, deadline)
}

/// `url` 이 None 이면 방언 주소. 테스트만 가짜 서버 주소를 넣는다.
fn fetch_at(
    conn: &'static Conn,
    url: Option<&str>,
    key: &str,
    cancel: &AtomicBool,
    timing: Timing,
    deadline: Duration,
) -> Result<Vec<String>, ModelsFail> {
    let dialect = Dialect::of(conn.id).ok_or(ModelsFail::Unsupported)?;
    let l = limits::get();
    let (max_bytes, max_items) = match dialect {
        Dialect::OpenRouter => (
            l.open_router_model_list_max_bytes,
            l.open_router_model_list_max_items,
        ),
        _ => (l.model_list_max_bytes, l.model_list_max_items),
    };
    let mut headers = match dialect {
        Dialect::Anthropic => anthropic::headers(key.to_owned()),
        Dialect::OpenAi => openai::headers(key.to_owned()),
        Dialect::Google => gemini::headers(key.to_owned()),
        Dialect::OpenRouter => Vec::new(),
    };
    headers.push(("User-Agent", USER_AGENT.to_owned()));
    headers.push(("Accept", "application/json".to_owned()));
    let req = Request {
        conn,
        method: Method::GET,
        url: url.unwrap_or(dialect.url()),
        headers: &headers,
        body: None,
        limit: max_bytes,
        deadline,
        cancel,
        timing,
    };
    let reply = client::fetch(&req).map_err(fail)?;
    let ids = parse(dialect, &reply.body, max_items)?;
    log::debug!(target: "ai", "model list conn={} ids={}", conn.id, ids.len());
    Ok(ids)
}

fn fail(fail: HttpFail) -> ModelsFail {
    match fail {
        HttpFail::Auth => ModelsFail::Refused,
        HttpFail::Limit => ModelsFail::Limited,
        HttpFail::Busy => ModelsFail::Busy,
        HttpFail::Timeout => ModelsFail::Timeout,
        HttpFail::Cancelled => ModelsFail::Cancelled,
        HttpFail::TooLarge => ModelsFail::TooLarge,
        HttpFail::Network { cause } => ModelsFail::Connect { cause },
        HttpFail::Blocked => ModelsFail::Connect {
            cause: "host not allowed".to_owned(),
        },
        HttpFail::Other { .. } => ModelsFail::Status,
    }
}

/// 목록 개수는 거르기 전 원소 수로 센다. 원소마다 ID 가 문자열이 아니면 목록 전체를 거부한다.
fn parse(dialect: Dialect, body: &[u8], max_items: usize) -> Result<Vec<String>, ModelsFail> {
    let root: Value = serde_json::from_slice(body).map_err(|_| ModelsFail::Format("not json"))?;
    let list = if dialect == Dialect::Google {
        "models"
    } else {
        "data"
    };
    let items =
        (root.get(list).and_then(Value::as_array)).ok_or(ModelsFail::Format("list missing"))?;
    if items.len() > max_items {
        return Err(ModelsFail::TooMany);
    }
    let mut ids = Vec::new();
    for item in items {
        let id = match dialect {
            Dialect::Google => (item.get("name").and_then(Value::as_str))
                .and_then(|name| name.strip_prefix("models/")),
            _ => item.get("id").and_then(Value::as_str),
        };
        let id = id.ok_or(ModelsFail::Format("model id missing"))?;
        if keep(dialect, item) {
            ids.push(id.to_owned());
        }
    }
    Ok(ids)
}

/// google 은 generateContent 지원만, openrouter 는 입력·출력 가격이 문자열 "0" 인 무료만("-1" 동적 라우터 제외).
fn keep(dialect: Dialect, item: &Value) -> bool {
    match dialect {
        Dialect::Google => (item
            .get("supportedGenerationMethods")
            .and_then(Value::as_array))
        .is_some_and(|methods| methods.iter().any(|m| m == "generateContent")),
        Dialect::OpenRouter => ["prompt", "completion"]
            .iter()
            .all(|k| item["pricing"][k] == "0"),
        Dialect::Anthropic | Dialect::OpenAi => true,
    }
}

#[cfg(test)]
#[path = "models_tests.rs"]
mod tests;
