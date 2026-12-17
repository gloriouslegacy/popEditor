// ai http openrouter 테스트: `ai::run` 을 거쳐 가짜 HTTP 서버로 openrouter 무료 연결 생성·실패 코드(spec F12)를 재현한다.
// 사용자 코드는 jobs 가 화면 오류로 쓰는 `RunError::app_error()` 그대로 비교한다.
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use super::body;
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

const KEY: &str = "sk-or-v1-test-p11-KEY-7d3a90";
const PROMPT: &str = "PROMPT-MARKER-openrouter-4e81";
const PAYLOAD: &str = r#"{"designs":[{"name":"가"}]}"#;
const PATH: &str = "/api/v1/chat/completions";
const PROCESSING: &str = ": OPENROUTER PROCESSING\n\n";
const DONE: &str = "data: [DONE]\n\n";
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
        provider: "openrouter".to_owned(),
        stdin: PROMPT.to_owned(),
        schema: r#"{"type":"object"}"#.to_owned(),
        attachments: Vec::new(),
        choice: model::normalize("openrouter", None, None),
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
        .find(|c| c.id == "openrouter")
        .expect("conn")
        .label_key
}

fn named(code: ErrorCode) -> Result<String, AppError> {
    Err(AppError::new(code, &[("provider", provider())]))
}

/// 이름 없는 data 이벤트들.
fn sse(chunks: &[Value]) -> String {
    chunks.iter().map(|c| format!("data: {c}\n\n")).collect()
}

fn chunk(content: Option<&str>, finish: Option<&str>) -> Value {
    json!({
        "object": "chat.completion.chunk",
        "choices": [{ "index": 0, "delta": { "content": content }, "finish_reason": finish }],
    })
}

fn text(t: &str) -> Value {
    chunk(Some(t), None)
}

fn stop() -> Value {
    chunk(Some(""), Some("stop"))
}

/// 공식 문서의 도중 오류 조각: HTTP 200 안의 `error` + `finish_reason: "error"`.
fn error_chunk(error: Value) -> Value {
    let mut c = chunk(Some(""), Some("error"));
    c["error"] = error;
    c
}

fn ok_stream(body: String) -> Step {
    Step::status(200)
        .header("Content-Type", "text/event-stream")
        .body(body)
}

/// 생성 성공 + T12.14(OpenRouter 몫): 첨부는 본문에 없고 jobs 가 만든 글 프롬프트만 간다. 주석 줄은 무시.
#[test]
fn generates_payload_with_bearer_header_only_and_no_attachment() {
    let (a, b) = PAYLOAD.split_at(9);
    let reasoning = json!({"choices": [{"delta": {"reasoning": "THINKING-MARKER"}}]});
    let body = format!(
        "{PROCESSING}{}{PROCESSING}{}{DONE}",
        sse(&[reasoning, text(a)]),
        sse(&[text(b), stop()])
    );
    let server = FakeServer::start(vec![ok_stream(body).chunks(7, Duration::ZERO)]);
    let mut req = input();
    req.attachments = vec![Attachment {
        source: "ATTACH-MARKER.png".into(),
        ext: ImageExt::Png,
        name: "ATTACH-MARKER.png".to_owned(),
    }];
    let got = call(&server.url(PATH), &req, key_ok);
    let raw = server.requests().concat();
    assert_eq!(got, Ok(PAYLOAD.to_owned()));
    let (head, body) = raw.split_once("\r\n\r\n").expect("request head");
    let first = head.lines().next().unwrap_or_default();
    assert_eq!(first, format!("POST {PATH} HTTP/1.1"));
    let auth = format!("authorization: Bearer {KEY}").to_lowercase();
    assert!(head.to_lowercase().contains(&auth), "{head}");
    assert_eq!(raw.matches(KEY).count(), 1, "key only in its header");
    let body: Value = serde_json::from_str(body).expect("json body");
    assert_eq!(body["model"], "meta/muse-ember-1.1:free");
    assert!(!first.contains("muse-ember"), "model id only in body");
    assert_eq!(body["stream"], true);
    let user_msg = json!([{"role": "user", "content": PROMPT}]);
    assert_eq!(body["messages"], user_msg);
    assert!(!raw.contains("ATTACH-MARKER") && !raw.contains("image_url"));
    let conn = CONNS.iter().find(|c| c.id == "openrouter").expect("conn");
    assert!(!conn.image_input, "jobs replaces images with text");
}

/// 강도가 없으면 본문은 모델·스트림·user 메시지만, 출력 상한은 보내지 않는다.
#[test]
fn body_has_only_model_stream_and_user_message() {
    let v: Value = serde_json::from_slice(&body("m/x:free", None, PROMPT)).unwrap();
    let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["messages", "model", "stream"]);
    assert_eq!(v["model"], "m/x:free");
}

/// T12.2: openrouter 401·403 → E_LOGIN(무료 연결), 429(재시도 2회 뒤) → E_LIMIT, 5xx → E_AI_BUSY.
#[test]
fn http_status_maps_to_user_codes() {
    let rows = [
        (vec![Step::status(401)], named(ErrorCode::Login), 1),
        (vec![Step::status(403)], named(ErrorCode::Login), 1),
        (vec![Step::status(429); 3], named(ErrorCode::Limit), 3),
        (vec![Step::status(503); 3], named(ErrorCode::AiBusy), 3),
        (vec![Step::status(502)], named(ErrorCode::AiBusy), 1),
    ];
    for (steps, want, n) in rows {
        let (got, seen) = go(steps);
        assert_eq!((user(got), seen), (want, n));
    }
}

/// T12.17: 스트림 도중 오류 code 로 분류 — 429 → E_LIMIT, 502 → E_AI_BUSY, 401 → E_LOGIN, 재시도 없음.
#[test]
fn stream_error_midway_is_classified_without_retry() {
    let rows = [
        (429, named(ErrorCode::Limit)),
        (502, named(ErrorCode::AiBusy)),
        (401, named(ErrorCode::Login)),
    ];
    for (code, want) in rows {
        let error = error_chunk(json!({"code": code, "message": "Provider disconnected"}));
        let body = format!("{}{DONE}", sse(&[text("{\"des"), error]));
        let (got, seen) = go(vec![ok_stream(body), ok_stream(String::new())]);
        assert_eq!((user(got), seen), (want, 1), "code {code}");
    }
}

/// T12.19: 그 밖 오류(HTTP 400·스트림 도중 오류)는 E_CLI 꼴 `<연결> 오류: <첫 줄 500자, 키 가림>`.
#[test]
fn other_errors_are_cli_shaped_with_key_masked() {
    redact::register_secret(KEY);
    let http_body = json!({"error": {"code": 400, "message": "bad model"}}).to_string();
    let long = format!("prompt too long {KEY} {}\nsecond line", "x".repeat(600));
    let stream = sse(&[error_chunk(json!({"code": 400, "message": long}))]);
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
    assert_eq!(details[0], "bad model");
    assert!(details[1].starts_with("prompt too long "), "{}", details[1]);
    assert!(!details[1].contains(KEY) && !details[1].contains("second"));
    assert_eq!(details[1].chars().count(), 500);
}

/// 스트림 오류에 message 가 없으면 detail 은 조각 원문이 아닌 고정 문구.
#[test]
fn stream_error_without_message_uses_fixed_detail() {
    let bare = error_chunk(json!({"code": "RAW-MARKER-r1"}));
    let e = go(vec![ok_stream(sse(&[bare]))]).0.expect_err("must fail");
    let params = [("provider", provider()), ("detail", UNKNOWN_DETAIL)];
    assert_eq!(e.app_error(), AppError::new(ErrorCode::Cli, &params));
    assert!(!format!("{:?}", e.cause).contains("RAW-MARKER"));
}

/// `[DONE]` 없이 끝남·stop 없음·length·content_filter·깨진 조각·끊긴 이벤트·모은 글 1MiB 초과 → E_BAD_RESPONSE.
#[test]
fn incomplete_or_oversized_stream_is_bad_response() {
    let big: Vec<_> = (0..17).map(|_| text(&"y".repeat(64_000))).collect();
    let ended = sse(&[text(PAYLOAD), stop()]);
    let length = chunk(None, Some("length"));
    let rows = [
        ended.clone(),
        format!("{}{DONE}", sse(&[text(PAYLOAD)])),
        format!("{}{DONE}", sse(&[text(PAYLOAD), length])),
        format!("{}{DONE}", sse(&[chunk(None, Some("content_filter"))])),
        format!("data: {{not json\n\n{ended}{DONE}"),
        format!("{ended}data: [DONE]"),
        format!("{}{DONE}", sse(&[big, vec![stop()]].concat())),
    ];
    let want = (named(ErrorCode::BadResponse), 1);
    for (i, body) in rows.into_iter().enumerate() {
        let (got, seen) = go(vec![ok_stream(body)]);
        assert_eq!((user(got), seen), want, "row {i}");
    }
}

/// 키(로그인으로 받은 OpenRouter 키)가 없으면 요청 없이 E_KEY_READ.
#[test]
fn missing_key_is_key_read_without_request() {
    let server = FakeServer::start(vec![Step::status(200)]);
    let got = call(&server.url(PATH), &input(), |_| Ok(None));
    assert_eq!(user(got), named(ErrorCode::KeyRead));
    assert_eq!(server.requests().len(), 0);
}

#[test]
fn openrouter_is_runnable() {
    assert!(runnable("openrouter"));
}

/// T18.7: 강도는 `reasoning.effort` 에 앱 이름 그대로.
#[test]
fn effort_goes_to_reasoning_effort() {
    for e in [
        Effort::Low,
        Effort::Medium,
        Effort::High,
        Effort::Xhigh,
        Effort::Max,
    ] {
        let v: Value = serde_json::from_slice(&body("m/x:free", Some(e), PROMPT)).unwrap();
        assert_eq!(v["reasoning"], json!({ "effort": e.as_str() }), "{e:?}");
    }
}

/// T18.7: 고정 무료 모델은 강도 목록이 비어 고른 강도가 null 로 낮춰지고, 가짜 서버가 받은 본문에 칸이 없다.
#[test]
fn chosen_effort_on_model_without_efforts_omits_reasoning() {
    for effort in [Some(Effort::High), None] {
        let stream = format!("{}{DONE}", sse(&[text(PAYLOAD), stop()]));
        let server = FakeServer::start(vec![ok_stream(stream)]);
        let mut req = input();
        req.choice.effort = effort;
        let got = call(&server.url(PATH), &req, key_ok);
        assert!(got.is_ok(), "run failed");
        let raw = server.requests().concat();
        let (_, body) = raw.split_once("\r\n\r\n").expect("request head");
        let v: Value = serde_json::from_str(body).expect("json body");
        assert!(v.get("reasoning").is_none(), "reasoning sent {effort:?}");
    }
}
