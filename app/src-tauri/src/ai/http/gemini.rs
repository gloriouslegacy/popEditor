// ai http gemini: Gemini generateContent 스트리밍 방언(순수, connect.md V-5) — 요청 주소·본문·헤더, SSE 조각 → 모은 글·끝 판정.
use serde_json::{json, Value};

use super::classify::{classify, HttpFail, UNKNOWN_DETAIL};
use super::sse::SseEvent;
use crate::ai::model::Effort;

const MODELS: &str = "https://generativelanguage.googleapis.com/v1beta/models/";

/// 모델은 주소 경로에 들어가므로 `[A-Za-z0-9._-]` 만 받고 빈 값·`.`·`..` 는 None(경로·쿼리 바꿔치기 차단).
/// 키는 쿼리(`key=`)에 넣지 않고 헤더로만 보낸다.
pub(super) fn url(model: &str) -> Option<String> {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    if matches!(model, "" | "." | "..") || !model.bytes().all(safe) {
        return None;
    }
    Some(format!("{MODELS}{model}:streamGenerateContent?alt=sse"))
}

/// 프롬프트는 user 내용 하나. system 칸은 쓰지 않는다.
/// 이미지 조각(`image::parts`)은 같은 `parts` 에 글보다 앞에 싣는다 [추정 — P30 실제 확인].
/// 강도는 `generationConfig.thinkingConfig.thinkingLevel`(값은 `level`). None 이면 칸 없이 모델 기본값(spec F18).
// shortcut: 출력 토큰 상한은 보내지 않는다, P14 모델별 표에서 다시 본다.
pub(super) fn body(effort: Option<Effort>, prompt: &str, images: Vec<Value>) -> Vec<u8> {
    let mut parts = images;
    parts.push(json!({ "text": prompt }));
    let mut body = json!({ "contents": [{ "role": "user", "parts": parts }] });
    if let Some(level) = effort.and_then(level) {
        body["generationConfig"] = json!({ "thinkingConfig": { "thinkingLevel": level } });
    }
    body.to_string().into_bytes()
}

/// 앱 강도 → thinkingLevel(회사 문서 thinking 안내의 generateContent 판: minimal·low·medium·high·xhigh, 소문자).
/// 문서에 max 단계가 없어 max 는 칸 없이 보낸다.
fn level(effort: Effort) -> Option<&'static str> {
    match effort {
        Effort::Max => None,
        e => Some(e.as_str()),
    }
}

/// 키는 `x-goog-api-key` 헤더에만.
pub(super) fn headers(key: String) -> Vec<(&'static str, String)> {
    vec![
        ("x-goog-api-key", key),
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

    /// 이벤트마다 이름 없는 응답 조각 하나. 별도 끝 이벤트가 없어 `finishReason == "STOP"` 이 끝이고,
    /// 다른 finishReason·`promptFeedback.blockReason` 은 실패다. 생각 조각(`thought: true`)은 넘긴다.
    /// [실측 공식 API 참조 2026-12-10] 필드 이름·STOP 뜻 / [추정 — P30 실제 확인] 스트림 도중 `error` 객체.
    pub(super) fn event(&mut self, ev: &SseEvent) -> Result<(), HttpFail> {
        let Ok(v) = serde_json::from_str::<Value>(&ev.data) else {
            self.fault = Some("chunk not json");
            return Ok(());
        };
        if v["error"].is_object() {
            return Err(stream_error(&v["error"]));
        }
        if v["promptFeedback"]["blockReason"].is_string() {
            self.fault = Some("prompt blocked");
            return Ok(());
        }
        let candidate = &v["candidates"][0];
        let parts = candidate["content"]["parts"].as_array().into_iter();
        for part in parts.flatten().filter(|p| p["thought"] != true) {
            let Some(piece) = part["text"].as_str() else {
                continue;
            };
            if self.text.len() + piece.len() > self.max {
                return Err(HttpFail::TooLarge);
            }
            self.text.push_str(piece);
        }
        match candidate["finishReason"].as_str() {
            Some("STOP") => self.done = true,
            Some(_) => self.fault = Some("finishReason not STOP"),
            None => {}
        }
        Ok(())
    }

    /// 깨진 조각이 없고 `finishReason == "STOP"` 을 받았을 때만 모은 글. 아니면 로그 전용 사유.
    pub(super) fn finish(self) -> Result<String, &'static str> {
        match (self.fault, self.done) {
            (Some(fault), _) => Err(fault),
            (None, false) => Err("no finishReason STOP"),
            (None, true) => Ok(self.text),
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
#[path = "gemini_tests.rs"]
mod tests;
