// ai http gemini 테스트: `ai::run` 을 거쳐 가짜 HTTP 서버로 google 키 연결 생성·실패 코드(spec F12)를 재현한다.
// 사용자 코드는 jobs 가 화면 오류로 쓰는 `RunError::app_error()` 그대로 비교한다.
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Url;
use serde_json::{json, Value};

use super::{body, url};
use crate::ai::conn::CONNS;
use crate::ai::http::classify::UNKNOWN_DETAIL;
use crate::ai::http::client::Timing;
use crate::ai::http::fake_server::{FakeServer, Step};
use crate::ai::http::run::Route;
use crate::ai::model::{self, Effort};
use crate::ai::run::{run_with, runnable, Attachment, Cause, Http, ImageExt, RunError, RunInput};
use crate::ai::RunErrorKind;
use crate::error::{AppError, ErrorCode};
use crate::redact;

const KEY: &str = "AIzaTest-p10-KEY-7f3c9d";
const PROMPT: &str = "PROMPT-MARKER-gemini-4d1a";
const PAYLOAD: &str = r#"{"designs":[{"name":"가"}]}"#;
const PATH: &str = "/v1beta/models/gemini-4-carbon:streamGenerateContent?alt=sse";
const FAST: Timing = Timing {
    connect: Duration::from_secs(1),
    backoff: [Duration::from_millis(1), Duration::from_millis(2)],
    second: Duration::from_millis(1),
    tick: Duration::from_millis(10),
};

type LoadKey = fn(&str) -> Result<Option<String>, AppError>;

fn key_ok(_: &str) -> Result<Option<String>, AppError> {
    Ok(Some(KEY.to_owned()))
}

fn input() -> RunInput {
    RunInput {
        provider: "google".to_owned(),
        stdin: PROMPT.to_owned(),
        schema: r#"{"type":"object"}"#.to_owned(),
        attachments: Vec::new(),
        choice: model::normalize("google", None, None),
        deadline: Duration::from_secs(10),
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

fn call(url: &str, input: &RunInput, key: LoadKey) -> Result<String, RunError> {
    let route = Route {
        url: Some(url),
        timing: FAST,
    };
    run_with(input, &|_| None, &Http { key, route })
}

/// 시나리오를 돌려 (결과, 받은 요청 수).
fn go(steps: Vec<Step>) -> (Result<String, RunError>, usize) {
    let server = FakeServer::start(steps);
    let got = call(&server.url(PATH), &input(), key_ok);
    (got, server.requests().len())
}

fn user(r: Result<String, RunError>) -> Result<String, AppError> {
    r.map_err(|e| e.app_error())
}

fn provider() -> &'static str {
    CONNS
        .iter()
        .find(|c| c.id == "google")
        .expect("conn")
        .label_key
}

fn named(code: ErrorCode) -> Result<String, AppError> {
    Err(AppError::new(code, &[("provider", provider())]))
}

/// 회사 스트림처럼 이벤트 이름 없이 data 만, 줄 끝은 CRLF.
fn sse(chunks: &[Value]) -> String {
    chunks
        .iter()
        .map(|c| format!("data: {c}\r\n\r\n"))
        .collect()
}

fn parts(parts: Value, finish: Option<&str>) -> Value {
    let mut candidate = json!({"content": {"role": "model", "parts": parts}, "index": 0});
    if let Some(reason) = finish {
        candidate["finishReason"] = json!(reason);
    }
    json!({"candidates": [candidate]})
}

fn text(t: &str) -> Value {
    parts(json!([{ "text": t }]), None)
}

fn stop() -> Value {
    parts(json!([{ "text": "" }]), Some("STOP"))
}

fn error(code: u16, message: &str) -> Value {
    json!({"error": {"code": code, "message": message, "status": "X"}})
}

fn ok_stream(body: String) -> Step {
    Step::status(200)
        .header("Content-Type", "text/event-stream")
        .body(body)
}

#[test]
fn generates_payload_from_stream_with_goog_header_only() {
    let (a, b) = PAYLOAD.split_at(9);
    let thought = json!([{ "text": "THINKING-MARKER", "thought": true }, { "text": a }]);
    let body = sse(&[
        parts(thought, None),
        parts(json!([{ "text": b }]), Some("STOP")),
    ]);
    let server = FakeServer::start(vec![ok_stream(body).chunks(7, Duration::ZERO)]);
    let mut req = input();
    req.attachments = vec![Attachment {
        source: "ATTACH-MARKER.svg".into(),
        ext: ImageExt::Svg,
        name: "ATTACH-MARKER.svg".to_owned(),
    }];
    let got = call(&server.url(PATH), &req, key_ok);
    let raw = server.requests().concat();
    assert_eq!(got, Ok(PAYLOAD.to_owned()));
    let (head, body) = raw.split_once("\r\n\r\n").expect("request head");
    let first = head.lines().next().unwrap_or_default();
    assert_eq!(first, format!("POST {PATH} HTTP/1.1"));
    let header = format!("x-goog-api-key: {KEY}").to_lowercase();
    assert!(head.to_lowercase().contains(&header), "{head}");
    assert_eq!(raw.matches(KEY).count(), 1, "key only in its header");
    let body: Value = serde_json::from_str(body).expect("json body");
    let user_item = json!([{"role": "user", "parts": [{"text": PROMPT}]}]);
    assert_eq!(body["contents"], user_item);
    assert!(
        !raw.contains("ATTACH-MARKER"),
        "svg goes as text, not image"
    );
}

/// 주소: 모델이 경로에, 스트리밍은 `alt=sse`, 키 쿼리 없음, 호스트는 연결 허용 목록.
#[test]
fn url_has_model_in_path_without_key_query_on_allowed_host() {
    let u = Url::parse(&url("gemini-4-carbon").expect("safe id")).expect("url");
    let google = CONNS.iter().find(|c| c.id == "google").expect("google");
    assert_eq!(u.scheme(), "https");
    assert!(google.hosts.contains(&u.host_str().unwrap_or_default()));
    assert_eq!(u.port(), None);
    let path = format!("{}?{}", u.path(), u.query().unwrap_or_default());
    assert_eq!(path, PATH);
    assert!(u.query_pairs().all(|(k, _)| k != "key"));
}

/// 본문은 user 내용 하나, system·생성 설정 칸 없음.
#[test]
fn body_has_user_contents_only() {
    let v: Value = serde_json::from_slice(&body(None, PROMPT, Vec::new())).unwrap();
    let want = json!({"contents": [{"role": "user", "parts": [{"text": PROMPT}]}]});
    assert_eq!(v, want);
}

/// T12.2: google 401·403·429(재시도 2회 뒤)·5xx → E_KEY·E_KEY·E_LIMIT·E_AI_BUSY.
#[test]
fn http_status_maps_to_user_codes() {
    let rows = [
        (vec![Step::status(401)], named(ErrorCode::Key), 1),
        (vec![Step::status(403)], named(ErrorCode::Key), 1),
        (vec![Step::status(429); 3], named(ErrorCode::Limit), 3),
        (vec![Step::status(503); 3], named(ErrorCode::AiBusy), 3),
        (vec![Step::status(500)], named(ErrorCode::AiBusy), 1),
    ];
    for (steps, want, n) in rows {
        let (got, seen) = go(steps);
        assert_eq!((user(got), seen), (want, n));
    }
}

/// T12.17·T12.2: 스트림 도중 error 객체는 그 code(HTTP 상태)로 분류하고 재시도하지 않는다.
#[test]
fn stream_error_midway_is_classified_by_code_without_retry() {
    let rows = [
        (error(429, "quota"), named(ErrorCode::Limit)),
        (error(503, "overloaded"), named(ErrorCode::AiBusy)),
        (error(500, "internal"), named(ErrorCode::AiBusy)),
        (error(401, "API key not valid"), named(ErrorCode::Key)),
    ];
    for (i, (err, want)) in rows.into_iter().enumerate() {
        let chunks = [text("{\"des"), err, stop()];
        let (got, seen) = go(vec![ok_stream(sse(&chunks)), ok_stream(String::new())]);
        assert_eq!((user(got), seen), (want, 1), "row {i}");
    }
}

/// T12.19: 그 밖 오류(HTTP 400·스트림 도중 오류)는 E_CLI 꼴 `<연결> 오류: <첫 줄 500자, 키 가림>`.
#[test]
fn other_errors_are_cli_shaped_with_key_masked() {
    redact::register_secret(KEY);
    let http_body = error(400, "API key not valid. Please pass a valid API key.").to_string();
    let long = format!("prompt too long {KEY} {}\nsecond line", "x".repeat(600));
    let stream = sse(&[text("{"), error(400, &long)]);
    let rows = [Step::status(400).body(http_body), ok_stream(stream)];
    let mut details = Vec::new();
    for step in rows {
        let e = go(vec![step]).0.expect_err("must fail");
        let Cause::Cli(RunErrorKind::Cli { detail: Some(d) }) = &e.cause else {
            panic!("{:?}", e.cause);
        };
        let params = [("provider", provider()), ("detail", d.as_str())];
        assert_eq!(e.app_error(), AppError::new(ErrorCode::Cli, &params));
        details.push(d.clone());
    }
    assert_eq!(
        details[0],
        "API key not valid. Please pass a valid API key."
    );
    assert!(details[1].starts_with("prompt too long "), "{}", details[1]);
    assert!(!details[1].contains(KEY) && !details[1].contains("second"));
    assert_eq!(details[1].chars().count(), 500);
}

/// 스트림 오류에 message 가 없으면 detail 은 원문이 아닌 고정 문구.
#[test]
fn stream_error_without_message_uses_fixed_detail() {
    let bare = json!({"error": {"code": 400, "status": "RAW-MARKER-g3"}});
    let e = go(vec![ok_stream(sse(&[bare]))]).0.expect_err("must fail");
    let params = [("provider", provider()), ("detail", UNKNOWN_DETAIL)];
    assert_eq!(e.app_error(), AppError::new(ErrorCode::Cli, &params));
    assert!(!format!("{:?}", e.cause).contains("RAW-MARKER"));
}

/// STOP 없이 끝남·끊긴 마지막 조각·다른 finishReason·프롬프트 차단·깨진 조각·모은 글 1MiB 초과 → E_BAD_RESPONSE.
#[test]
fn unfinished_or_blocked_stream_is_bad_response() {
    let big: Vec<_> = (0..17).map(|_| text(&"y".repeat(64_000))).collect();
    let blocked = json!({"promptFeedback": {"blockReason": "SAFETY"}});
    let rows = [
        sse(&[text(PAYLOAD)]),
        format!("{}data: {}", sse(&[text(PAYLOAD)]), stop()),
        sse(&[text(PAYLOAD), parts(json!([]), Some("SAFETY"))]),
        sse(&[parts(json!([{ "text": PAYLOAD }]), Some("MAX_TOKENS"))]),
        sse(&[blocked]),
        format!("data: {{not json\r\n\r\n{}", sse(&[text(PAYLOAD), stop()])),
        sse(&[big, vec![stop()]].concat()),
    ];
    let want = (named(ErrorCode::BadResponse), 1);
    for (i, body) in rows.into_iter().enumerate() {
        let (got, seen) = go(vec![ok_stream(body)]);
        assert_eq!((user(got), seen), want, "row {i}");
    }
}

/// 모델 ID 는 주소 경로에 들어가므로 경로 구분·점 세그먼트·URL 특수 문자가 들면 요청 없이 거부.
#[test]
fn unsafe_model_id_is_rejected_without_request() {
    let bads = [
        "../x", "a/../b", "a//b", "a/b", "", ".", "..", "a?b", "a%2Fb",
    ];
    for bad in bads {
        let server = FakeServer::start(vec![ok_stream(sse(&[text(PAYLOAD), stop()]))]);
        let mut req = input();
        req.choice.model = Some(bad);
        let got = call(&server.url(PATH), &req, key_ok);
        assert_eq!(user(got), named(ErrorCode::BadResponse), "{bad:?}");
        assert_eq!(server.requests().len(), 0, "{bad:?}");
    }
    assert!(url("gemini-2.5-flash-preview-05-20").is_some());
}

#[test]
fn missing_key_is_key_read_without_request() {
    let server = FakeServer::start(vec![Step::status(200)]);
    let got = call(&server.url(PATH), &input(), |_| Ok(None));
    assert_eq!(user(got), named(ErrorCode::KeyRead));
    assert_eq!(server.requests().len(), 0);
}

#[test]
fn google_is_runnable() {
    assert!(runnable("google"));
}

/// 가짜 서버가 받은 요청 본문(강도 단계가 low~xhigh 인 모델). 본문 원문은 실패 메시지에 싣지 않는다.
fn sent_body(effort: Option<Effort>) -> Value {
    let server = FakeServer::start(vec![ok_stream(sse(&[text(PAYLOAD), stop()]))]);
    let mut req = input();
    req.choice.model = Some("gemini-4-hydrogen");
    req.choice.effort = effort;
    let got = call(&server.url(PATH), &req, key_ok);
    assert!(got.is_ok(), "run failed");
    let raw = server.requests().concat();
    let (_, body) = raw.split_once("\r\n\r\n").expect("request head");
    serde_json::from_str(body).expect("json body")
}

/// T18.7: 고른 강도는 `generationConfig.thinkingConfig.thinkingLevel` 에 소문자 이름으로, null 이면 칸 없음.
/// max 는 모델 목록 안으로 낮춰 xhigh, 문서에 없는 max 를 그대로 받으면 칸 없음.
#[test]
fn effort_goes_to_thinking_level_and_null_omits_it() {
    let rows = [
        (Effort::Low, "low"),
        (Effort::Medium, "medium"),
        (Effort::High, "high"),
        (Effort::Xhigh, "xhigh"),
        (Effort::Max, "xhigh"),
    ];
    for (e, want) in rows {
        let config = json!({ "thinkingConfig": { "thinkingLevel": want } });
        assert_eq!(sent_body(Some(e))["generationConfig"], config, "{e:?}");
    }
    let none = sent_body(None);
    assert!(
        none.get("generationConfig").is_none(),
        "config sent for null"
    );
    let max: Value = serde_json::from_slice(&body(Some(Effort::Max), PROMPT, Vec::new())).unwrap();
    assert!(max.get("generationConfig").is_none(), "config sent for max");
}
