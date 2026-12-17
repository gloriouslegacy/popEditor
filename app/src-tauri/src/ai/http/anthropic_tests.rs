// ai http anthropic 테스트: `ai::run` 을 거쳐 가짜 HTTP 서버로 anthropic 연결 생성·실패 코드(spec F12)를 재현한다.
// 사용자 코드는 jobs 가 화면 오류로 쓰는 `RunError::app_error()` 그대로 비교한다.
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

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

const KEY: &str = "sk-ant-test-p8b-KEY-7f3a9c";
const PROMPT: &str = "PROMPT-MARKER-anthropic-51d0";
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
        provider: "anthropic".to_owned(),
        stdin: PROMPT.to_owned(),
        schema: r#"{"type":"object"}"#.to_owned(),
        attachments: Vec::new(),
        choice: model::normalize("anthropic", None, None),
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
    let got = call(&server.url("/v1/messages"), &input(), key_ok);
    (got, server.requests().len())
}

fn user(r: Result<String, RunError>) -> Result<String, AppError> {
    r.map_err(|e| e.app_error())
}

fn provider() -> &'static str {
    CONNS
        .iter()
        .find(|c| c.id == "anthropic")
        .expect("conn")
        .label_key
}

fn named(code: ErrorCode) -> Result<String, AppError> {
    Err(AppError::new(code, &[("provider", provider())]))
}

fn sse(events: &[Event]) -> String {
    events
        .iter()
        .map(|(e, d)| format!("event: {e}\ndata: {d}\n\n"))
        .collect()
}

fn ev(name: &'static str, data: Value) -> Event {
    (name, data.to_string())
}

fn delta(kind: &str, field: &str, text: &str) -> Event {
    let delta = json!({"type": kind, field: text});
    ev("content_block_delta", json!({"index": 0, "delta": delta}))
}

fn text(t: &str) -> Event {
    delta("text_delta", "text", t)
}

fn stop() -> Event {
    ev("message_stop", json!({"type": "message_stop"}))
}

fn start() -> Event {
    ev("message_start", json!({"type": "message_start"}))
}

fn error_event(kind: &str, message: &str) -> Event {
    let error = json!({"type": kind, "message": message});
    ev("error", json!({"type": "error", "error": error}))
}

fn ok_stream(body: String) -> Step {
    Step::status(200)
        .header("Content-Type", "text/event-stream")
        .body(body)
}

#[test]
fn generates_payload_from_stream_with_key_header_only() {
    let (a, b) = PAYLOAD.split_at(9);
    let body = sse(&[
        start(),
        ev("ping", json!({"type": "ping"})),
        delta("thinking_delta", "thinking", "THINKING-MARKER"),
        text(a),
        text(b),
        ev("message_delta", json!({"delta": {"stop_reason": "end"}})),
        stop(),
    ]);
    let server = FakeServer::start(vec![ok_stream(body).chunks(7, Duration::ZERO)]);
    let mut req = input();
    req.attachments = vec![Attachment {
        source: "ATTACH-MARKER.svg".into(),
        ext: ImageExt::Svg,
        name: "ATTACH-MARKER.svg".to_owned(),
    }];
    let got = call(&server.url("/v1/messages"), &req, key_ok);
    let raw = server.requests().concat();
    assert_eq!(got, Ok(PAYLOAD.to_owned()));
    let (head, body) = raw.split_once("\r\n\r\n").expect("request head");
    let first = head.lines().next().unwrap_or_default();
    assert_eq!(first, "POST /v1/messages HTTP/1.1");
    let head = head.to_lowercase();
    let key_line = format!("x-api-key: {}", KEY.to_lowercase());
    assert!(head.contains(&key_line), "{head}");
    assert!(head.contains("anthropic-version: 2023-06-01"), "{head}");
    assert_eq!(raw.matches(KEY).count(), 1, "key only in its header");
    let body: Value = serde_json::from_str(body).expect("json body");
    let messages = json!([{"role": "user", "content": PROMPT}]);
    assert_eq!(body["model"], "claude-opus-5-5");
    assert_eq!(body["stream"], true);
    assert_eq!(body["messages"], messages);
    assert!(body.get("system").is_none(), "{body}");
    assert!(
        !raw.contains("ATTACH-MARKER"),
        "svg goes as text, not image"
    );
}

/// T12.2: anthropic 401·403·429(재시도 2회 뒤)·5xx·연결 실패 → E_KEY·E_KEY·E_LIMIT·E_AI_BUSY·E_NETWORK.
#[test]
fn http_status_maps_to_user_codes() {
    let rows = [
        (vec![Step::status(401)], named(ErrorCode::Key), 1),
        (vec![Step::status(403)], named(ErrorCode::Key), 1),
        (vec![Step::status(429); 3], named(ErrorCode::Limit), 3),
        (vec![Step::status(500)], named(ErrorCode::AiBusy), 1),
    ];
    for (steps, want, n) in rows {
        let (got, seen) = go(steps);
        assert_eq!((user(got), seen), (want, n));
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    let url = format!("http://127.0.0.1:{port}/v1/messages");
    let e = call(&url, &input(), key_ok).expect_err("closed port");
    assert_eq!(e.app_error(), AppError::new(ErrorCode::Network, &[]));
    assert!(e.why.is_some_and(|w| !w.contains(KEY)));
}

/// T12.17: 스트림 도중 한도 → 재시도 없이 E_LIMIT, 과부하 → E_AI_BUSY.
#[test]
fn stream_error_midway_is_limit_or_busy_without_retry() {
    let rows = [
        ("rate_limit_error", named(ErrorCode::Limit)),
        ("overloaded_error", named(ErrorCode::AiBusy)),
    ];
    for (kind, want) in rows {
        let events = [start(), text("{\"des"), error_event(kind, "slow"), stop()];
        let (got, seen) = go(vec![ok_stream(sse(&events)), ok_stream(String::new())]);
        assert_eq!((user(got), seen), (want, 1), "{kind}");
    }
}

/// T12.2: 스트림 도중 인증·권한 오류도 HTTP 401·403 과 같이 키 연결은 E_KEY.
#[test]
fn stream_auth_errors_are_key() {
    for kind in ["authentication_error", "permission_error"] {
        let events = [start(), error_event(kind, "invalid x-api-key")];
        let (got, seen) = go(vec![ok_stream(sse(&events))]);
        assert_eq!((user(got), seen), (named(ErrorCode::Key), 1), "{kind}");
    }
}

/// T12.19: 그 밖 오류(HTTP 400·스트림 도중 오류)는 E_CLI 꼴 `<연결> 오류: <첫 줄 500자, 키 가림>`.
#[test]
fn other_errors_are_cli_shaped_with_key_masked() {
    redact::register_secret(KEY);
    let error = json!({"type": "invalid_request_error", "message": "model: bad"});
    let http_body = json!({"type": "error", "error": error}).to_string();
    let long = format!("prompt too long {KEY} {}\nsecond line", "x".repeat(600));
    let stream = sse(&[start(), error_event("invalid_request_error", &long)]);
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
    assert_eq!(details[0], "model: bad");
    assert!(details[1].starts_with("prompt too long "), "{}", details[1]);
    assert!(!details[1].contains(KEY) && !details[1].contains("second"));
    assert_eq!(details[1].chars().count(), 500);
}

/// 스트림 error 이벤트에 message 가 없으면 detail 은 원문이 아닌 고정 문구.
#[test]
fn stream_error_without_message_uses_fixed_detail() {
    let bare = json!({"type": "error", "error": {"type": "RAW-MARKER-a7"}});
    let body = sse(&[start(), ev("error", bare)]);
    let e = go(vec![ok_stream(body)]).0.expect_err("must fail");
    let params = [("provider", provider()), ("detail", UNKNOWN_DETAIL)];
    assert_eq!(e.app_error(), AppError::new(ErrorCode::Cli, &params));
    assert!(!format!("{:?}", e.cause).contains("RAW-MARKER"));
}

/// 끝 이벤트(`message_stop`) 없이 끝남·끊긴 이벤트·깨진 조각·모은 글 1MiB 초과 → E_BAD_RESPONSE.
#[test]
fn incomplete_or_oversized_stream_is_bad_response() {
    let big: Vec<_> = (0..17).map(|_| text(&"y".repeat(64_000))).collect();
    let broken = ("content_block_delta", "{not json".to_owned());
    let rows = [
        sse(&[start(), text(PAYLOAD)]),
        format!("{}event: message_stop\ndata: {{}}", sse(&[text(PAYLOAD)])),
        sse(&[broken, text(PAYLOAD), stop()]),
        sse(&[big, vec![stop()]].concat()),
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
    let got = call(&server.url("/v1/messages"), &input(), |_| Ok(None));
    assert_eq!(user(got), named(ErrorCode::KeyRead));
    assert_eq!(server.requests().len(), 0);
}

#[test]
fn unknown_conn_is_no_provider_without_key_read() {
    let server = FakeServer::start(vec![Step::status(200)]);
    let mut unknown = input();
    unknown.provider = "nope".to_owned();
    let got = call(&server.url("/v1/messages"), &unknown, |_| {
        panic!("key must not be read")
    });
    assert_eq!(user(got), Err(AppError::new(ErrorCode::NoProvider, &[])));
    assert_eq!(server.requests().len(), 0);
    assert!(!runnable("nope") && runnable("anthropic"));
}

/// 가짜 서버가 받은 요청 본문. 본문 원문은 실패 메시지에 싣지 않는다.
fn sent_body(effort: Option<Effort>) -> Value {
    let server = FakeServer::start(vec![ok_stream(sse(&[text(PAYLOAD), stop()]))]);
    let mut req = input();
    req.choice.effort = effort;
    let got = call(&server.url("/v1/messages"), &req, key_ok);
    assert!(got.is_ok(), "run failed");
    let raw = server.requests().concat();
    let (_, body) = raw.split_once("\r\n\r\n").expect("request head");
    serde_json::from_str(body).expect("json body")
}

/// T18.7: 고른 강도는 `output_config.effort` 에 앱 이름 그대로, null 이면 칸 없음.
#[test]
fn effort_goes_to_output_config_and_null_omits_it() {
    for e in [
        Effort::Low,
        Effort::Medium,
        Effort::High,
        Effort::Xhigh,
        Effort::Max,
    ] {
        assert_eq!(
            sent_body(Some(e))["output_config"],
            json!({ "effort": e.as_str() })
        );
    }
    let none = sent_body(None);
    assert!(
        none.get("output_config").is_none(),
        "output_config sent for null effort"
    );
}

/// T18.7 낮춤(방언 공용 `run::effort`): 그 모델 목록 밖 강도는 목록 안 낮은 값, 강도 없는 모델·null 은 싣지 않음.
/// anthropic·openai 고정 목록은 모두 다섯 값이라 목록이 짧은 google 모델로 낮춤을 본다.
#[test]
fn effort_is_lowered_into_model_list_or_dropped() {
    use crate::ai::http::run::effort;
    let carbon = effort("google", "gemini-4-carbon", Some(Effort::Max));
    assert_eq!(carbon, Some(Effort::High));
    let opus = effort("anthropic", "claude-opus-5-5", Some(Effort::Max));
    assert_eq!(opus, Some(Effort::Max));
    let free = model::catalog("openrouter").models[0];
    assert_eq!(effort("openrouter", free, Some(Effort::High)), None);
    assert_eq!(effort("anthropic", "claude-opus-5-5", None), None);
}
