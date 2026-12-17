// ai http openai: OpenAI Responses 방언(순수, connect.md V-5) — 요청 본문·헤더, SSE 이벤트 → 모은 글·끝 판정.
use serde_json::{json, Value};

use super::classify::{classify, HttpFail, UNKNOWN_DETAIL};
use super::sse::SseEvent;
use crate::ai::model::Effort;

pub(super) const URL: &str = "https://api.openai.com/v1/responses";

/// 프롬프트는 user 입력 항목 하나. system 역할·instructions·temperature 같은 칸은 넣지 않는다(명세 F12).
/// `store: false` — 앱은 저장된 응답을 다시 쓰지 않으므로 회사 쪽에 남기지 않는다(명세 F12).
/// 이미지 조각(`image::parts`)이 있으면 content 를 `input_text` → `input_image` 순서의 배열로 싣는다 [추정 — P30 실제 확인].
/// 강도는 `reasoning.effort`, 값 이름은 앱 강도와 같다(low·medium·high·xhigh·max — 회사 문서 reasoning 안내).
/// None 이면 칸 없이 모델 기본값(spec F18).
// shortcut: 출력 토큰 상한은 요청 칸이 [실측]으로 확인되지 않아 보내지 않는다, P14 모델별 표에서 다시 본다.
pub(super) fn body(
    model: &str,
    effort: Option<Effort>,
    prompt: &str,
    images: Vec<Value>,
) -> Vec<u8> {
    let content = if images.is_empty() {
        json!(prompt)
    } else {
        let text = json!({ "type": "input_text", "text": prompt });
        Value::Array(std::iter::once(text).chain(images).collect())
    };
    let mut body = json!({
        "model": model,
        "stream": true,
        "store": false,
        "input": [{ "role": "user", "content": content }],
    });
    if let Some(e) = effort {
        body["reasoning"] = json!({ "effort": e.as_str() });
    }
    body.to_string().into_bytes()
}

/// 키는 `Authorization: Bearer` 헤더에만.
pub(super) fn headers(key: String) -> Vec<(&'static str, String)> {
    vec![
        ("authorization", format!("Bearer {key}")),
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

    /// 출력 글 조각만 모으고(추론 요약·거절 조각은 넘김) `response.completed` 이면 끝.
    /// `response.failed`·`error` 는 분류해 멈추고, `response.incomplete` 는 끝이 아니다.
    pub(super) fn event(&mut self, ev: &SseEvent) -> Result<(), HttpFail> {
        match ev.event.as_str() {
            "response.output_text.delta" => self.delta(&ev.data),
            "response.completed" => {
                self.done = true;
                Ok(())
            }
            "response.incomplete" => {
                self.fault = Some("response.incomplete");
                Ok(())
            }
            "response.failed" | "error" => Err(stream_error(&ev.data)),
            _ => Ok(()),
        }
    }

    fn delta(&mut self, data: &str) -> Result<(), HttpFail> {
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            self.fault = Some("delta not json");
            return Ok(());
        };
        let Some(piece) = v["delta"].as_str() else {
            self.fault = Some("output_text.delta without delta");
            return Ok(());
        };
        if self.text.len() + piece.len() > self.max {
            return Err(HttpFail::TooLarge);
        }
        self.text.push_str(piece);
        Ok(())
    }

    /// 깨진 조각이 없고 `response.completed` 를 받았을 때만 모은 글. 아니면 로그 전용 사유.
    pub(super) fn finish(self) -> Result<String, &'static str> {
        match (self.fault, self.done) {
            (Some(fault), _) => Err(fault),
            (None, false) => Err("no response.completed"),
            (None, true) => Ok(self.text),
        }
    }
}

/// 스트림 도중 오류 코드를 같은 뜻의 HTTP 상태로 바꿔 상태 분류표(첫 줄 500자·가림 포함)를 그대로 쓴다.
/// 오류 객체는 `response.failed` 의 `response.error`, `error` 이벤트의 `error` 또는 이벤트 자체.
fn stream_error(data: &str) -> HttpFail {
    let v = serde_json::from_str::<Value>(data).unwrap_or(Value::Null);
    let err = [&v["response"]["error"], &v["error"]]
        .into_iter()
        .find(|e| e.is_object())
        .unwrap_or(&v);
    // `subscription_sharing_usage_limit_exceeded` 만 명세 F12 값, 나머지 코드는 [추정 — P30 실제 확인].
    let status = match err["code"].as_str().or(err["type"].as_str()) {
        Some("invalid_api_key" | "authentication_error") => 401,
        Some("insufficient_permissions" | "permission_error") => 403,
        Some(
            "rate_limit_exceeded"
            | "insufficient_quota"
            | "subscription_sharing_usage_limit_exceeded",
        ) => 429,
        Some("server_is_overloaded") => 503,
        Some("server_error") => 500,
        _ => 400,
    };
    // message 가 없으면 이벤트 JSON 원문 대신 고정 문구 — 날 JSON 은 사용자에게 뜻이 없다.
    let message = err["message"].as_str().unwrap_or(UNKNOWN_DETAIL);
    classify(status, message.as_bytes())
}

#[cfg(test)]
#[path = "openai_tests.rs"]
mod tests;
