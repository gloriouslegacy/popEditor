// ai usage: 연결별 AI 사용량을 읽어 공통 값으로 바꾼다(spec F13). 해석은 순수 함수, 실행은 연결 파일마다 하나.
// 실패는 종류만 올리고 로그는 남기지 않는다(CLI 출력 원문·경로가 실리지 않게, 종단은 cache).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "401 뒤 조회 재개(F13 T13.3)가 부름")
)]
mod cache;
mod claude;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "cache 에 Codex 조회(F13 T13.3)를 이으면 부름")
)]
mod codex;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "cache 에 Codex 조회(F13 T13.3)를 이으면 부름")
)]
mod codex_server;
mod openrouter;

use super::http::usage::UsageFail;
use chrono::{DateTime, Utc};
use popeditor_core::limits;
use serde_json::Value;
use std::io;

pub(crate) use cache::{Usage, UsageCache};

/// 사용량 창 종류(선언 순서 = 화면 순서). `ModelWeekly` 는 `Weekly` 와 섞이지 않게 따로 둔다(상태줄에는 넣지 않음).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum WindowKind {
    FiveHour,
    Weekly,
    /// `model_name` 을 거친 모델 이름.
    ModelWeekly(String),
    /// 오늘 무료 요청 수. `used` 는 한도를 넘어도 자르지 않는다.
    FreeToday {
        used: u64,
        limit: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UsageWindow {
    pub kind: WindowKind,
    /// 사용한 %(0~100, 반올림 전).
    pub used_percent: f64,
    pub resets_at: Option<DateTime<Utc>>,
}

/// 성공한 조회 하나의 값.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reading {
    pub windows: Vec<UsageWindow>,
    /// 계정 종류. 모르거나 알려 주지 않는 연결이면 None.
    pub plan: Option<String>,
}

impl From<Vec<UsageWindow>> for Reading {
    fn from(windows: Vec<UsageWindow>) -> Self {
        Self {
            windows,
            plan: None,
        }
    }
}

/// 조회 실패 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Missing,
    Timeout,
    Cancelled,
    TooLarge,
    /// 작업 폴더 생성·CLI 실행 실패.
    Exec(io::ErrorKind),
    /// 출력에서 쓸 수 있는 창을 찾지 못함(구독 로그인이 아닌 경우 포함).
    Unreadable,
    /// 429. 회사가 쉬라고 한 초(`Retry-After`), 없으면 None.
    RateLimited(Option<u64>),
    /// 토큰 거절(401·403).
    Unauthorized,
    /// 서버에 연결하지 못했거나 도중에 끊김.
    Network,
    /// 그 밖 응답 상태 코드.
    Status(u16),
    /// CLI 가 저장한 파일을 읽지 못함(일반 파일이 아니면 `InvalidInput`).
    File(io::ErrorKind),
    /// 저장된 API 키가 없음.
    KeyMissing,
    /// 키 저장소가 잠겨 API 키를 읽지 못함.
    KeyLocked,
    /// 잠김이 아닌 키 저장소 실패.
    KeyStore,
}

fn failure(fail: UsageFail) -> Failure {
    match fail {
        UsageFail::Refused => Failure::Unauthorized,
        UsageFail::Limited(secs) => Failure::RateLimited(secs),
        UsageFail::Timeout => Failure::Timeout,
        UsageFail::Cancelled => Failure::Cancelled,
        UsageFail::TooLarge => Failure::TooLarge,
        UsageFail::Connect { .. } => Failure::Network,
        UsageFail::Status(code) => Failure::Status(code),
    }
}

/// 숫자가 아니면 값 없음, 범위를 벗어나면 0~100 으로 자른다.
fn percent(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .filter(|n| n.is_finite())
        .map(|n| n.clamp(0.0, 100.0))
}

/// 보이지 않거나 글 방향을 바꾸는 서식 문자와 줄·문단 구분자.
fn is_hidden(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}')
}

/// 제어·서식 문자를 빼고 상한 글자 수로 자른다. 남는 글자가 없으면 None.
fn model_name(raw: &str) -> Option<String> {
    let name: String = raw
        .chars()
        .filter(|c| !c.is_control() && !is_hidden(*c))
        .take(limits::get().usage_model_name_max_chars)
        .collect();
    (!name.trim().is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn percent_is_clamped_and_rejects_non_numbers() {
        let got =
            [json!(-3), json!(41.5), json!(250), json!("9"), json!(null)].map(|v| percent(&v));
        assert_eq!(got, [Some(0.0), Some(41.5), Some(100.0), None, None]);
    }

    #[test]
    fn model_name_drops_control_chars_and_is_cut_at_40_chars() {
        assert_eq!(model_name("가\u{1b}나\n다").as_deref(), Some("가나다"));
        assert_eq!(model_name(&"모".repeat(41)), Some("모".repeat(40)));
        assert_eq!(model_name("\n \t"), None);
    }

    #[test]
    fn model_name_drops_invisible_and_bidi_chars() {
        let hidden = "\u{AD}\u{61C}\u{180E}\u{200B}\u{200F}\u{2028}\u{2029}\u{202E}\
            \u{2060}\u{2069}\u{206F}\u{FEFF}\u{FFF9}\u{E0041}";
        for c in hidden.chars() {
            let name = format!("{c}No{c}va{c}");
            assert_eq!(model_name(&name).as_deref(), Some("Nova"), "{c:?}");
        }
        assert_eq!(model_name(hidden), None);
        assert_eq!(model_name("\u{200B} \u{202E}"), None);
    }
}
