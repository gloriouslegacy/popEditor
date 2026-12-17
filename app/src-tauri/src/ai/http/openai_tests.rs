// ai http openai 테스트: `ai::run` 을 거쳐 가짜 HTTP 서버로 openai 키 연결 생성·실패 코드(spec F12)를 재현한다.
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

const KEY: &str = "sk-proj-test-p9-KEY-2b8e41";
const PROMPT: &str = "PROMPT-MARKER-openai-9c27";
const PAYLOAD: &str = r#"{"designs":[{"name":"가"}]}"#;
const FAST: Timing = Timing {
    connect: Duration::from_secs(1),
    backoff: [Duration::from_millis(1), Duration::from_millis(2)],
    second: Duration::from_millis(1),
    tick: Duration::from_millis(10),
};

type LoadKey = fn(&str) -> Result<Option<String>, AppError>;
type Event = (&'static str, String);

fn key_ok(_: &str) -> Result<Option<String>, AppError> {
    Ok(Some(KEY.to_owned()))
}

fn input() -> RunInput {
    RunInput {
        provider: "openai".to_owned(),
        stdin: PROMPT.to_owned(),
        schema: r#"{"type":"object"}"#.to_owned(),
        attachments: Vec::new(),
        choice: model::normalize("openai", None, None),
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
    let got = call(&server.url("/v1/responses"), &input(), key_ok);
    (got, server.requests().len())
}

fn user(r: Result<String, RunError>) -> Result<String, AppError> {
    r.map_err(|e| e.app_error())
}

fn provider() -> &'static str {
    CONNS
        .iter()
        .find(|c| c.id == "openai")
        .expect("conn")
        .label_key
}

fn named(code: ErrorCode) -> Result<String, AppError> {
    Err(AppError::new(code, &[("provider", provider())]))
}

/// 회사 스트림처럼 data 의 `type` 도 이벤트 이름과 같게 둔다.
fn sse(events: &[Event]) -> String {
    events
        .iter()
        .map(|(e, d)| format!("event: {e}\ndata: {d}\n\n"))
        .collect()
}

fn ev(name: &'static str, mut data: Value) -> Event {
    data["type"] = json!(name);
    (name, data.to_string())
}

fn created() -> Event {
    ev(
        "response.created",
        json!({"response": {"status": "in_progress"}}),
    )
}

fn text(t: &str) -> Event {
    let data = json!({"output_index": 0, "content_index": 0, "delta": t});
    ev("response.output_text.delta", data)
}

fn completed() -> Event {
    ev(
        "response.completed",
        json!({"response": {"status": "completed"}}),
    )
}

fn failed(code: &str, message: &str) -> Event {
    let error = json!({"code": code, "message": message});
    ev(
        "response.failed",
        json!({"response": {"status": "failed", "error": error}}),
    )
}

fn error_event(code: &str, message: &str) -> Event {
    ev(
        "error",
        json!({"code": code, "message": message, "param": null}),
    )
}

fn ok_stream(body: String) -> Step {
    Step::status(200)
        .header("Content-Type", "text/event-stream")
        .body(body)
}

#[test]
fn generates_payload_from_stream_with_bearer_header_only() {
    let (a, b) = PAYLOAD.split_at(9);
    let reasoning = json!({"delta": "THINKING-MARKER"});
    let body = sse(&[
        created(),
        ev("response.reasoning_summary_text.delta", reasoning),
        text(a),
        text(b),
        ev("response.output_text.done", json!({"text": PAYLOAD})),
        completed(),
    ]);
    let server = FakeServer::start(vec![ok_stream(body).chunks(7, Duration::ZERO)]);
    let mut req = input();
    req.attachments = vec![Attachment {
        source: "ATTACH-MARKER.svg".into(),
        ext: ImageExt::Svg,
        name: "ATTACH-MARKER.svg".to_owned(),
    }];
    let got = call(&server.url("/v1/responses"), &req, key_ok);
    let raw = server.requests().concat();
    assert_eq!(got, Ok(PAYLOAD.to_owned()));
    let (head, body) = raw.split_once("\r\n\r\n").expect("request head");
    let first = head.lines().next().unwrap_or_default();
    assert_eq!(first, "POST /v1/responses HTTP/1.1");
    let auth = format!("authorization: Bearer {KEY}").to_lowercase();
    assert!(head.to_lowercase().contains(&auth), "{head}");
    assert_eq!(raw.matches(KEY).count(), 1, "key only in its header");
    let body: Value = serde_json::from_str(body).expect("json body");
    let user_item = json!([{"role": "user", "content": PROMPT}]);
    assert_eq!(body["model"], "gpt-6.2-astra");
    assert_eq!(body["stream"], true);
    assert_eq!(body["input"], user_item);
    assert_eq!(body["store"], false, "key mode also opts out of storage");
    assert!(
        !raw.contains("ATTACH-MARKER"),
        "svg goes as text, not image"
    );
}

/// 본문은 `store: false` 를 보내고 system 역할·instructions·금지 칸이 없다.
#[test]
fn body_sends_store_false_without_forbidden_fields() {
    let v: Value = serde_json::from_slice(&body("m", None, PROMPT, Vec::new())).unwrap();
    assert_eq!(v["store"], false);
    assert_eq!(v["stream"], true);
    for field in ["instructions", "temperature", "top_p", "max_output_tokens"] {
        assert!(v.get(field).is_none(), "{field}: {v}");
    }
    assert_eq!(v["input"], json!([{"role": "user", "content": PROMPT}]));
}

/// T12.2: openai 401·403·429(재시도 2회 뒤)·5xx → E_KEY·E_KEY·E_LIMIT·E_AI_BUSY.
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

/// T12.17: 스트림 도중 한도(구독 한도 포함) → 재시도 없이 E_LIMIT, 과부하·서버 오류 → E_AI_BUSY.
#[test]
fn stream_error_midway_is_limit_or_busy_without_retry() {
    let rows = [
        (
            failed("rate_limit_exceeded", "slow"),
            named(ErrorCode::Limit),
        ),
        (
            error_event("subscription_sharing_usage_limit_exceeded", "plan"),
            named(ErrorCode::Limit),
        ),
        (
            error_event("server_is_overloaded", "busy"),
            named(ErrorCode::AiBusy),
        ),
        (failed("server_error", "oops"), named(ErrorCode::AiBusy)),
    ];
    for (i, (error, want)) in rows.into_iter().enumerate() {
        let events = [created(), text("{\"des"), error, completed()];
        let (got, seen) = go(vec![ok_stream(sse(&events)), ok_stream(String::new())]);
        assert_eq!((user(got), seen), (want, 1), "row {i}");
    }
}

/// T12.2: 스트림 도중 인증 오류도 HTTP 401 과 같이 키 연결은 E_KEY.
#[test]
fn stream_auth_error_is_key() {
    let events = [
        created(),
        error_event("invalid_api_key", "Incorrect API key"),
    ];
    let (got, seen) = go(vec![ok_stream(sse(&events))]);
    assert_eq!((user(got), seen), (named(ErrorCode::Key), 1));
}

/// T12.19: 그 밖 오류(HTTP 400·스트림 도중 오류)는 E_CLI 꼴 `<연결> 오류: <첫 줄 500자, 키 가림>`.
#[test]
fn other_errors_are_cli_shaped_with_key_masked() {
    redact::register_secret(KEY);
    let error = json!({"type": "invalid_request_error", "code": null, "message": "bad model"});
    let http_body = json!({"error": error}).to_string();
    let long = format!("prompt too long {KEY} {}\nsecond line", "x".repeat(600));
    let stream = sse(&[created(), failed("invalid_prompt", &long)]);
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

/// 스트림 오류에 message 가 없으면 detail 은 이벤트 원문이 아닌 고정 문구.
#[test]
fn stream_error_without_message_uses_fixed_detail() {
    let bare = [
        ev("error", json!({"code": "RAW-MARKER-e1"})),
        ev(
            "response.failed",
            json!({"response": {"error": {"code": "RAW-MARKER-f2"}}}),
        ),
    ];
    for event in bare {
        let e = go(vec![ok_stream(sse(&[created(), event]))])
            .0
            .expect_err("must fail");
        let params = [("provider", provider()), ("detail", UNKNOWN_DETAIL)];
        assert_eq!(e.app_error(), AppError::new(ErrorCode::Cli, &params));
        assert!(
            !format!("{:?}", e.cause).contains("RAW-MARKER"),
            "{:?}",
            e.cause
        );
    }
}

/// `response.completed` 없이 끝남·끊긴 이벤트·`response.incomplete`·깨진 조각·모은 글 1MiB 초과 → E_BAD_RESPONSE.
#[test]
fn incomplete_or_oversized_stream_is_bad_response() {
    let big: Vec<_> = (0..17).map(|_| text(&"y".repeat(64_000))).collect();
    let broken = ("response.output_text.delta", "{not json".to_owned());
    let incomplete = json!({"response": {"incomplete_details": {"reason": "max_output_tokens"}}});
    let rows = [
        sse(&[created(), text(PAYLOAD)]),
        format!(
            "{}event: response.completed\ndata: {{}}",
            sse(&[text(PAYLOAD)])
        ),
        sse(&[text(PAYLOAD), ev("response.incomplete", incomplete)]),
        sse(&[broken, text(PAYLOAD), completed()]),
        sse(&[big, vec![completed()]].concat()),
    ];
    let want = (named(ErrorCode::BadResponse), 1);
    for (i, body) in rows.into_iter().enumerate() {
        let (got, seen) = go(vec![ok_stream(body)]);
        assert_eq!((user(got), seen), want, "row {i}");
    }
}

#[test]
fn missing_key_is_key_read_without_request() {
    let server = FakeServer::start(vec![Step::status(200)]);
    let got = call(&server.url("/v1/responses"), &input(), |_| Ok(None));
    assert_eq!(user(got), named(ErrorCode::KeyRead));
    assert_eq!(server.requests().len(), 0);
}

#[test]
fn openai_is_runnable() {
    assert!(runnable("openai"));
}

/// 가짜 서버가 받은 요청 본문. 본문 원문은 실패 메시지에 싣지 않는다.
fn sent_body(effort: Option<Effort>) -> Value {
    let server = FakeServer::start(vec![ok_stream(sse(&[text(PAYLOAD), completed()]))]);
    let mut req = input();
    req.choice.effort = effort;
    let got = call(&server.url("/v1/responses"), &req, key_ok);
    assert!(got.is_ok(), "run failed");
    let raw = server.requests().concat();
    let (_, body) = raw.split_once("\r\n\r\n").expect("request head");
    serde_json::from_str(body).expect("json body")
}

/// T18.7: 고른 강도는 `reasoning.effort` 에 앱 이름 그대로, null 이면 칸 없음.
#[test]
fn effort_goes_to_reasoning_and_null_omits_it() {
    for e in [
        Effort::Low,
        Effort::Medium,
        Effort::High,
        Effort::Xhigh,
        Effort::Max,
    ] {
        assert_eq!(
            sent_body(Some(e))["reasoning"],
            json!({ "effort": e.as_str() })
        );
    }
    let none = sent_body(None);
    assert!(
        none.get("reasoning").is_none(),
        "reasoning sent for null effort"
    );
}
