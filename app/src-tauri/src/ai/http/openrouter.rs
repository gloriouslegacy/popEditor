// ai http openrouter: OpenRouter chat completions 스트리밍 방언(순수, connect.md V-5) — 요청 본문·헤더, SSE 조각 → 모은 글·끝 판정.
use serde_json::{json, Value};

use super::classify::{classify, HttpFail, UNKNOWN_DETAIL};
use super::sse::SseEvent;
use crate::ai::model::Effort;

pub(super) const URL: &str = "https://openrouter.ai/api/v1/chat/completions";

/// 프롬프트는 user 메시지 하나, 모델 ID 는 본문 칸으로만(주소 경로에 넣지 않는다).
/// 첨부 이미지는 넣지 않는다 — 무료 연결은 jobs 가 이미지 설명 글로 바꾼 프롬프트만 보낸다(명세 F12 텍스트 대체).
/// 강도는 `reasoning.effort`, 값 이름은 앱 강도와 같다(low·medium·high·xhigh·max — 회사 Chat Completions 참조).
/// None 이면 칸 없이 모델 기본값(spec F18).
// shortcut: 출력 토큰 상한은 보내지 않는다, P14 모델별 표에서 다시 본다.
pub(super) fn body(model: &str, effort: Option<Effort>, prompt: &str) -> Vec<u8> {
    let mut body = json!({
        "model": model,
        "stream": true,
        "messages": [{ "role": "user", "content": prompt }],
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
    stop: bool,
    done: bool,
    fault: Option<&'static str>,
}

impl Collect {
    pub(super) fn new(max: usize) -> Self {
        Self {
            text: String::new(),
            max,
            stop: false,
            done: false,
            fault: None,
        }
    }

    /// 이벤트마다 이름 없는 조각 하나, 끝은 `data: [DONE]`. `: OPENROUTER PROCESSING` 주석은 SSE 파서가 버린다.
    /// `choices[0].delta.content` 만 모으고 `finish_reason` 은 `stop` 만 성공, 도중 오류는 `error` 객체.
    /// [실측 공식 스트리밍 문서 2026-12-10] `[DONE]`·주석·도중 오류 `error.code` 숫자 / [추정 — P30 실제 확인] length·content_filter 외 finish_reason 값.
    pub(super) fn event(&mut self, ev: &SseEvent) -> Result<(), HttpFail> {
        if ev.data == "[DONE]" {
            self.done = true;
            return Ok(());
        }
        let Ok(v) = serde_json::from_str::<Value>(&ev.data) else {
            self.fault = Some("chunk not json");
            return Ok(());
        };
        if v["error"].is_object() {
            return Err(stream_error(&v["error"]));
        }
        let choice = &v["choices"][0];
        if let Some(piece) = choice["delta"]["content"].as_str() {
            if self.text.len() + piece.len() > self.max {
                return Err(HttpFail::TooLarge);
            }
            self.text.push_str(piece);
        }
        match choice["finish_reason"].as_str() {
            Some("stop") => self.stop = true,
            Some(_) => self.fault = Some("finish_reason not stop"),
            None => {}
        }
        Ok(())
    }

    /// 깨진 조각이 없고 `finish_reason == "stop"` 과 `[DONE]` 을 모두 받았을 때만 모은 글. 아니면 로그 전용 사유.
    pub(super) fn finish(self) -> Result<String, &'static str> {
        match (self.fault, self.stop, self.done) {
            (Some(fault), _, _) => Err(fault),
            (None, false, _) => Err("no finish_reason stop"),
            (None, true, false) => Err("no [DONE]"),
            (None, true, true) => Ok(self.text),
        }
    }
}

/// 오류 객체의 `code` 는 HTTP 상태 숫자라 상태 분류표(첫 줄 500자·가림 포함)를 그대로 쓴다.
/// message 가 없으면 날 JSON 대신 고정 문구.
fn stream_error(err: &Value) -> HttpFail {
    let code = err["code"].as_u64().and_then(|c| u16::try_from(c).ok());
    let message = err["message"].as_str().unwrap_or(UNKNOWN_DETAIL);
    classify(code.unwrap_or(400), message.as_bytes())
}

#[cfg(test)]
#[path = "openrouter_tests.rs"]
mod tests;
