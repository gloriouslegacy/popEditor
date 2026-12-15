//! 수치 한계 — `app/shared/limits.json` 단일 원천을 한 번만 읽는다(지연 초기화). 순수 함수.
//! 키는 [`Limits`] 필드라 오타는 컴파일 때, JSON 의 빠진 키·틀린 타입은 [`check_all`](앱 시작 때) 에서 잡힌다.

use std::fmt;
use std::sync::OnceLock;

use serde::Deserialize;

/// 컴파일 때 넣는다(파일 I/O 아님). 화면도 같은 파일을 읽는다.
const LIMITS_JSON: &str = include_str!("../../../../shared/limits.json");

/// `limits.json` 의 키 전부(camelCase). 글자 수는 char 단위.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub preset_name_min_chars: usize,
    pub preset_name_max_chars: usize,
    pub preset_size_min_px: u32,
    pub preset_size_max_px: u32,
    pub grid_min: u32,
    pub grid_max: u32,
    pub outputs_min: usize,
    pub dpi_min: u32,
    pub dpi_max: u32,
    pub file_name_pattern_min_chars: usize,
    pub file_name_pattern_max_chars: usize,
    /// 확장자 뺀 파일 이름 상한(확장자·타일 번호 여유 포함). 경로 전체 길이는 export 몫.
    pub file_name_max_chars: usize,
    pub brand_logos_max: usize,
    pub brand_colors_max: usize,
    pub required_texts_max: usize,
    pub required_text_min_chars: usize,
    pub required_text_max_chars: usize,
    pub safe_margin_max_percent_of_side: u32,
    pub pdf_page_max_mm: u32,
    pub elements_max: usize,
    pub element_pos_min_px: i32,
    pub element_pos_max_px: i32,
    pub element_size_min_px: u32,
    pub element_size_max_px: u32,
    /// 회전은 [최소, 최대) — 최대는 포함하지 않는다(F2 정규화).
    pub element_rotation_min_deg: f64,
    pub element_rotation_max_deg: f64,
    pub text_size_min_px: u32,
    pub text_size_max_px: u32,
    pub text_max_chars: usize,
    /// 줄 간격 배수 [최소, 최대].
    pub line_height_min: f64,
    pub line_height_max: f64,
    pub path_d_max_chars: usize,
    pub prompt_max_chars: usize,
    pub attachments_max: usize,
    pub designs_min: usize,
    pub designs_max: usize,
    pub attachment_image_max_bytes: usize,
    pub attachment_pdf_max_bytes: usize,
    pub pdf_page_max_area_px: usize,
    pub pdf_child_memory_max_bytes: usize,
    pub project_name_max_chars: usize,
    pub edit_message_max_chars: usize,
    pub chat_lines_max: usize,
    pub chat_reply_max_chars: usize,
    pub image_note_max_chars: usize,
    pub edit_ops_max: usize,
    /// design.json 읽기·수정 요청 시안 JSON 바이트 상한. 요소 500개 × 글자 500자가 `\u00XX` 로 이스케이프돼도 담기는 크기.
    pub design_file_max_bytes: usize,
    /// chat.json·undo.json 읽기 바이트 상한(F7-1). 넘으면 손상 취급.
    pub chat_file_max_bytes: usize,
    /// AI HTTPS 응답 SSE 의 줄 하나·이벤트 하나(event + data) 원본 바이트 상한.
    pub sse_event_max_bytes: usize,
    /// AI 로 보내는 첨부 이미지의 디코딩 전 픽셀 수 상한(connect.md V-8).
    pub attachment_image_max_pixels: u64,
    /// AI 로 보내는 첨부 이미지를 이 긴 변 이하로 줄인다(connect.md V-8).
    pub attachment_image_max_edge_px: u32,
    /// 연결 한도(회사 문서의 MB 를 10진 바이트로): Anthropic 이미지 하나의 base64 길이.
    pub anthropic_image_max_base64_bytes: usize,
    /// Gemini 요청 본문 전체(글 + 이미지).
    pub gemini_request_max_bytes: usize,
    /// OpenAI(ChatGPT 포함) 요청 본문 전체(글 + 이미지).
    pub openai_request_max_bytes: usize,
    /// 브라우저로 여는 주소 바이트 상한(로그인 주소 4096자 규칙과 같은 값).
    pub link_url_max_bytes: usize,
    /// CLI 로그인 마감(spec F12): 넘기면 트리를 죽이고 `로그인 필요`.
    pub cli_login_deadline_secs: u64,
    /// CLI 로그아웃 마감(connect.md V-7).
    pub cli_logout_deadline_secs: u64,
    /// CLI 로그인·로그아웃 stdout·stderr 를 합쳐 읽어 볼 바이트. 넘는 출력은 읽어서 버린다.
    pub cli_login_output_max_bytes: usize,
    /// CLI 로그인 붙여넣기 코드 글자 수 상한(1 이상).
    pub cli_login_code_max_chars: usize,
    /// 세션당 코드 쓰기 횟수 상한. 누적 바이트 상한은 이 값 × (`cli_login_code_max_chars` + 1).
    pub cli_login_code_max_writes: usize,
    /// 클립보드 읽기 한 번의 시간 제한(spec F5). 넘기면 E_CLIPBOARD_READ, 남은 읽기 스레드의 결과는 버린다.
    pub clipboard_read_timeout_secs: u64,
    /// CLI 사용량 조회 한 번의 마감(spec F13).
    pub usage_cli_deadline_secs: u64,
    /// HTTPS 사용량 조회 한 번의 마감.
    pub usage_http_deadline_secs: u64,
    /// 사용량 조회 CLI 출력·HTTPS 응답 바이트 상한. 넘으면 실패.
    pub usage_output_max_bytes: usize,
    /// 모델별 사용량 창에 보이는 모델 이름 글자 수.
    pub usage_model_name_max_chars: usize,
    /// 조회 한 번에서 쓰는 사용량 창 수. 넘는 창은 버린다.
    pub usage_windows_max: usize,
    /// 성공한 사용량 값을 자동 조회가 그대로 쓰는 시간.
    pub usage_auto_fresh_secs: u64,
    /// 직접 새로고침 최소 간격.
    pub usage_force_gap_secs: u64,
    /// 조회가 실패했을 때 옛 값을 보이는 시간.
    pub usage_stale_max_secs: u64,
    /// 429·401 로 거절됐을 때 옛 값을 보이는 시간.
    pub usage_stale_refused_max_secs: u64,
    /// 실패한 뒤 자동 조회를 쉬는 시간의 처음 값. 실패가 이어지면 두 배씩 는다.
    pub usage_retry_min_secs: u64,
    pub usage_retry_max_secs: u64,
    /// `Retry-After` 없는 429 뒤 자동 조회를 쉬는 시간.
    pub usage_rate_limit_default_secs: u64,
    /// `Retry-After` 상한.
    pub usage_rate_limit_max_secs: u64,
    /// 앱 종료 때 도는 사용량 조회가 프로세스를 정리하기를 기다리는 시간.
    pub usage_exit_wait_secs: u64,
    /// CLI 가 저장한 로그인·설정 파일 바이트 상한. 넘으면 실패.
    pub usage_token_file_max_bytes: usize,
    /// 로그인 파일의 접근 토큰 글자 수(1 이상). 밖이면 토큰 없음.
    pub usage_token_max_chars: usize,
    /// 로그인 파일의 계정 ID 글자 수(1 이상). 밖이면 계정 ID 없음.
    pub usage_account_id_max_chars: usize,
    /// `codex app-server` 사용량 조회 한 번의 마감.
    pub usage_app_server_deadline_secs: u64,
    /// 모델 목록 조회 한 번의 마감(spec F12, connect.md V-9).
    pub model_list_deadline_secs: u64,
    /// 모델 목록 응답 바이트 상한. 넘으면 실패.
    pub model_list_max_bytes: usize,
    /// 모델 목록에서 쓰는 항목 수 상한.
    pub model_list_max_items: usize,
    /// OpenRouter 모델 목록 응답 바이트 상한(목록이 커서 따로 둔다).
    pub open_router_model_list_max_bytes: usize,
    /// OpenRouter 모델 목록 항목 수 상한.
    pub open_router_model_list_max_items: usize,
    /// `models-cache.json` 바이트 상한.
    pub models_cache_max_bytes: usize,
    /// 로그인 토큰/키 교환 한 번의 마감(connect.md V-5).
    pub auth_exchange_deadline_secs: u64,
    /// 로그인 토큰/키 교환 응답 바이트 상한. 넘으면 실패.
    pub auth_exchange_max_bytes: usize,
    /// ChatGPT ID 토큰 바이트 상한(connect.md V-6). 디코딩 전에 자른다.
    pub id_token_max_bytes: usize,
    /// JWKS 응답 바이트 상한.
    pub jwks_max_bytes: usize,
    /// JWKS `keys[]` 개수 상한.
    pub jwks_max_keys: usize,
    /// 토큰 교환 응답의 access·refresh·id 토큰 하나 바이트 상한.
    pub oauth_token_max_bytes: usize,
    /// 토큰 교환 응답 `expires_in` 상한(초).
    pub oauth_expires_max_secs: u64,
}

/// `limits.json` 이 [`Limits`] 와 맞지 않음(빠진 키·틀린 타입). 원인은 serde_json 오류.
#[derive(Debug)]
pub struct LimitsError(serde_json::Error);

impl fmt::Display for LimitsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "limits.json does not match Limits: {}", self.0)
    }
}

impl std::error::Error for LimitsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

fn parse(json: &str) -> Result<Limits, LimitsError> {
    serde_json::from_str(json).map_err(LimitsError)
}

/// 모든 키의 존재·타입 검사. 앱 시작 때 한 번 불러 [`get`] 이 패닉하지 않음을 보장한다.
pub fn check_all() -> Result<(), LimitsError> {
    parse(LIMITS_JSON).map(|_| ())
}

/// 수치 한계. [`check_all`] 이 실패하는 파일이면 첫 호출에서 패닉한다.
pub fn get() -> &'static Limits {
    static LIMITS: OnceLock<Limits> = OnceLock::new();
    LIMITS.get_or_init(|| parse(LIMITS_JSON).expect("embedded limits.json must pass check_all"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, Value};

    fn keys() -> Map<String, Value> {
        serde_json::from_str(LIMITS_JSON).expect("limits.json is a JSON object")
    }

    #[test]
    fn check_all_passes_for_embedded_file() {
        assert!(check_all().is_ok());
        assert_eq!(get().preset_name_max_chars, 40);
        assert_eq!(get().design_file_max_bytes, 4 << 20);
        assert_eq!(get().chat_file_max_bytes, 4 << 20);
        assert_eq!(get().sse_event_max_bytes, 64 << 10);
        assert_eq!(get().attachment_image_max_pixels, 40_000_000);
        assert_eq!(get().anthropic_image_max_base64_bytes, 10_000_000);
        assert_eq!(get().gemini_request_max_bytes, 20_000_000);
        assert_eq!(get().openai_request_max_bytes, 512_000_000);
        assert_eq!(get().attachment_image_max_edge_px, 2048);
        assert_eq!(get().link_url_max_bytes, 4096);
        assert_eq!(get().cli_login_deadline_secs, 600);
        assert_eq!(get().cli_logout_deadline_secs, 30);
        assert_eq!(get().cli_login_output_max_bytes, 64 << 10);
        assert_eq!(get().cli_login_code_max_chars, 2048);
        assert_eq!(get().cli_login_code_max_writes, 5);
        assert_eq!(get().clipboard_read_timeout_secs, 5);
        assert_eq!(get().usage_cli_deadline_secs, 30);
        assert_eq!(get().usage_http_deadline_secs, 10);
        assert_eq!(get().usage_output_max_bytes, 64 << 10);
        assert_eq!(get().usage_model_name_max_chars, 40);
        assert_eq!(get().usage_windows_max, 16);
        assert_eq!(get().usage_auto_fresh_secs, 300);
        assert_eq!(get().usage_force_gap_secs, 3);
        assert_eq!(get().usage_stale_max_secs, 1800);
        assert_eq!(get().usage_stale_refused_max_secs, 86400);
        assert_eq!(get().usage_retry_min_secs, 30);
        assert_eq!(get().usage_retry_max_secs, 900);
        assert_eq!(get().usage_rate_limit_default_secs, 300);
        assert_eq!(get().usage_rate_limit_max_secs, 3600);
        assert_eq!(get().usage_exit_wait_secs, 3);
        assert_eq!(get().usage_token_file_max_bytes, 64 << 10);
        assert_eq!(get().usage_token_max_chars, 8192);
        assert_eq!(get().usage_account_id_max_chars, 128);
        assert_eq!(get().usage_app_server_deadline_secs, 40);
        assert_eq!(get().model_list_deadline_secs, 10);
        assert_eq!(get().model_list_max_bytes, 1 << 20);
        assert_eq!(get().model_list_max_items, 500);
        assert_eq!(get().open_router_model_list_max_bytes, 4 << 20);
        assert_eq!(get().open_router_model_list_max_items, 2000);
        assert_eq!(get().models_cache_max_bytes, 1 << 20);
        assert_eq!(get().auth_exchange_deadline_secs, 15);
        assert_eq!(get().auth_exchange_max_bytes, 64 << 10);
        assert_eq!(get().id_token_max_bytes, 16 << 10);
        assert_eq!(get().jwks_max_bytes, 64 << 10);
        assert_eq!(get().jwks_max_keys, 16);
        assert_eq!(get().oauth_token_max_bytes, 16 << 10);
        assert_eq!(get().oauth_expires_max_secs, 86400);
    }

    /// JSON 의 키마다 하나씩 빼면 오류 — 파일의 키 ⊆ 필수 필드. 위 테스트(필드 ⊆ 파일)와 합쳐 둘이 같다.
    #[test]
    fn every_missing_key_is_an_error_not_a_panic() {
        let all = keys();
        assert!(!all.is_empty());
        for key in all.keys() {
            let mut m = all.clone();
            m.remove(key);
            let err = parse(&Value::Object(m).to_string()).expect_err(key);
            assert!(err.to_string().contains(key.as_str()), "{key}: {err}");
        }
    }

    #[test]
    fn wrong_type_is_an_error() {
        let mut m = keys();
        m.insert("gridMax".into(), Value::from(-1));
        assert!(parse(&Value::Object(m).to_string()).is_err());
    }
}
