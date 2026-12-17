// ai http anthropic: Anthropic Messages 방언(순수, connect.md V-5) — 요청 본문·헤더, SSE 이벤트 → 모은 글·끝 판정.
use serde_json::{json, Value};

use super::classify::{classify, HttpFail, UNKNOWN_DETAIL};
use super::sse::SseEvent;
use crate::ai::model::Effort;

pub(super) const URL: &str = "https://api.anthropic.com/v1/messages";
const VERSION: &str = "2023-06-01";
// shortcut: 출력 토큰 상한은 정해진 값이 없어 고정 32000, 모델별 상한 표(P14)가 생기면 다시 본다.
const MAX_TOKENS: u32 = 32_000;

/// 프롬프트는 user 메시지 하나. 구조화 출력 칸은 쓰지 않는다(프롬프트 문서에 스키마가 들어 있다).
/// 이미지 조각(`image::parts`)이 있으면 content 를 블록 배열로 바꿔 이미지 → 글 순서로 싣는다(회사 문서 권장 순서).
/// 강도는 `output_config.effort`, 값 이름은 앱 강도와 같다(low·medium·high·xhigh·max — 회사 문서 effort 페이지).
/// None 이면 칸 없이 모델 기본값(spec F18).
pub(super) fn body(
    model: &str,
    effort: Option<Effort>,
    prompt: &str,
    images: Vec<Value>,
) -> Vec<u8> {
    let content = if images.is_empty() {
        json!(prompt)
    } else {
        let mut blocks = images;
        blocks.push(json!({ "type": "text", "text": prompt }));
        Value::Array(blocks)
    };
    let mut body = json!({
        "model": model,
        "max_tokens": MAX_TOKENS,
        "stream": true,
        "messages": [{ "role": "user", "content": content }],
    });
    if let Some(e) = effort {
        body["output_config"] = json!({ "effort": e.as_str() });
    }
    body.to_string().into_bytes()
}

/// 키는 `x-api-key` 헤더에만.
pub(super) fn headers(key: String) -> Vec<(&'static str, String)> {
    vec![
        ("x-api-key", key),
        ("anthropic-version", VERSION.to_owned()),
        ("content-type", "application/json".to_owned()),
    ]
}

/// 스트림의 글 조각을 모은다. `max` 바이트를 넘으면 TooLarge.
pub(super) struct Collect {
    text: String,
    max: usize,
    done: bool,
    fault: Option<&'static str>,
}

impl Collect {
    pub(super) fn new(max: usize) -> Self {
        Self {
            text: String::new(),
            max,
            done: false,
            fault: None,
        }
    }

    /// 글 조각만 모으고(생각·도구 조각은 넘김) `message_stop` 이면 끝, `error` 이벤트는 분류해 멈춘다.
    pub(super) fn event(&mut self, ev: &SseEvent) -> Result<(), HttpFail> {
        match ev.event.as_str() {
            "content_block_delta" => self.delta(&ev.data),
            "message_stop" => {
                self.done = true;
                Ok(())
            }
            "error" => Err(stream_error(&ev.data)),
            _ => Ok(()),
        }
    }

    fn delta(&mut self, data: &str) -> Result<(), HttpFail> {
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            self.fault = Some("delta not json");
            return Ok(());
        };
        if v["delta"]["type"] != "text_delta" {
            return Ok(());
        }
        let Some(piece) = v["delta"]["text"].as_str() else {
            self.fault = Some("text_delta without text");
            return Ok(());
        };
        if self.text.len() + piece.len() > self.max {
            return Err(HttpFail::TooLarge);
        }
        self.text.push_str(piece);
        Ok(())
    }

    /// 깨진 조각이 없고 `message_stop` 을 받았을 때만 모은 글. 아니면 로그 전용 사유.
    pub(super) fn finish(self) -> Result<String, &'static str> {
        match (self.fault, self.done) {
            (Some(fault), _) => Err(fault),
            (None, false) => Err("no message_stop"),
            (None, true) => Ok(self.text),
        }
    }
}

/// 스트림 도중 오류 종류를 문서상 같은 뜻의 HTTP 상태로 바꿔 상태 분류표(첫 줄 500자·가림 포함)를 그대로 쓴다.
/// message 가 없으면 날 JSON 대신 고정 문구.
fn stream_error(data: &str) -> HttpFail {
    let v = serde_json::from_str::<Value>(data).unwrap_or(Value::Null);
    let status = match v["error"]["type"].as_str() {
        Some("authentication_error") => 401,
        Some("permission_error") => 403,
        Some("rate_limit_error") => 429,
        Some("overloaded_error") => 529,
        Some("api_error") => 500,
        _ => 400,
    };
    let message = v["error"]["message"].as_str().unwrap_or(UNKNOWN_DETAIL);
    classify(status, message.as_bytes())
}

#[cfg(test)]
#[path = "anthropic_tests.rs"]
mod tests;
