use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use super::*;
use crate::ai::http::fake_server::{FakeServer, Step};

const TOKEN: &str = "Bearer usage-test-token";
const LONG: Duration = Duration::from_secs(60);

fn auth() -> Vec<(&'static str, String)> {
    vec![
        ("Authorization", TOKEN.to_owned()),
        ("ChatGPT-Account-Id", "acc-1".to_owned()),
    ]
}

/// 응답 하나를 가짜 서버로 받는다. 받은 요청 원문도 돌려준다.
fn call(steps: Vec<Step>) -> (Result<Vec<u8>, UsageFail>, Vec<String>) {
    let server = FakeServer::start(steps);
    let cancel = AtomicBool::new(false);
    let out = get_at(Target::Codex, &server.url("/u"), &auth(), &cancel, LONG);
    (out, server.requests())
}

fn fail(step: Step) -> UsageFail {
    call(vec![step]).0.expect_err("must fail")
}

#[test]
fn ok_body_and_request_headers() {
    let (out, seen) = call(vec![Step::status(200).body("{\"a\":1}")]);
    assert_eq!(out, Ok(b"{\"a\":1}".to_vec()));
    let head = seen[0].to_lowercase();
    assert!(head.starts_with("get /u http/1.1\r\n"), "{head}");
    let agent = format!("user-agent: popeditor/{}", env!("CARGO_PKG_VERSION"));
    for line in [
        agent.as_str(),
        "accept: application/json",
        "authorization: bearer usage-test-token",
        "chatgpt-account-id: acc-1",
    ] {
        assert_eq!(head.lines().filter(|l| *l == line).count(), 1, "{line}");
    }
}

#[test]
fn t13_13_status_kinds_without_retry() {
    let date = "Wed, 21 Oct 2015 07:28:00 GMT";
    let cases = [
        (Step::status(401), UsageFail::Refused),
        (Step::status(403), UsageFail::Refused),
        (Step::status(429), UsageFail::Limited(None)),
        (
            Step::status(429).header("Retry-After", "7200"),
            UsageFail::Limited(Some(7200)),
        ),
        (
            Step::status(429).header("Retry-After", date),
            UsageFail::Limited(Some(0)),
        ),
        (Step::status(404), UsageFail::Status(404)),
        (Step::status(500), UsageFail::Status(500)),
        (Step::status(503), UsageFail::Status(503)),
        (Step::status(529), UsageFail::Status(529)),
    ];
    for (step, want) in cases {
        let (out, seen) = call(vec![step.body("secret body"), Step::status(200)]);
        assert_eq!(out, Err(want.clone()));
        assert_eq!(seen.len(), 1, "{want:?} must not be retried");
    }
}

#[test]
fn t13_13_retry_after_seconds_date_or_none() {
    let now = DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z")
        .expect("now")
        .to_utc();
    let cases = [
        ("0", Some(0)),
        (" 90 ", Some(90)),
        ("Mon, 14 Dec 2026 10:02:00 GMT", Some(120)),
        ("Mon, 14 Dec 2026 09:00:00 GMT", Some(0)),
        ("-5", None),
        ("1.5", None),
        ("soon", None),
        ("", None),
    ];
    for (value, want) in cases {
        assert_eq!(retry_after_secs(value, now), want, "{value:?}");
    }
}

#[test]
fn t13_11_redirect_is_not_followed() {
    let other = FakeServer::start(vec![Step::status(200).body("stolen")]);
    for status in [301, 302, 307, 308] {
        let step = Step::status(status).header("Location", &other.url("/x"));
        assert_eq!(fail(step), UsageFail::Status(status));
    }
    assert!(other.requests().is_empty());
}

#[test]
fn body_limit_is_64kib() {
    let max = limits::get().usage_output_max_bytes;
    let body = |n: usize| Step::status(200).body(vec![b'x'; n]);
    assert_eq!(call(vec![body(max)]).0.expect("at limit").len(), 64 << 10);
    assert_eq!(fail(body(max + 1)), UsageFail::TooLarge);
}

#[test]
fn deadline_covers_head_and_body() {
    let head = Step::status(200).delay(Duration::from_secs(5));
    let body = Step::status(200)
        .body("x".repeat(50))
        .chunks(1, Duration::from_millis(200));
    for step in [head, body] {
        let server = FakeServer::start(vec![step]);
        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        let deadline = Duration::from_millis(300);
        let out = get_at(Target::OpenRouter, &server.url("/"), &[], &cancel, deadline);
        assert_eq!(out, Err(UsageFail::Timeout));
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}

#[test]
fn cancel_stops_waiting() {
    let server = FakeServer::start(vec![Step::status(200).delay(Duration::from_secs(5))]);
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let setter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::Relaxed);
    });
    let started = Instant::now();
    let out = get_at(Target::Codex, &server.url("/"), &auth(), &cancel, LONG);
    setter.join().expect("setter");
    assert_eq!(out, Err(UsageFail::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn connect_failure_cause_has_no_url_or_token() {
    let cancel = AtomicBool::new(false);
    let dropped = fail(Step::drop_conn());
    let broken = [("Authorization", format!("{TOKEN}\n"))];
    let invalid = get_at(Target::Codex, "http://127.0.0.1:1/", &broken, &cancel, LONG);
    for out in [dropped, invalid.expect_err("invalid header value")] {
        let UsageFail::Connect { cause } = &out else {
            panic!("{out:?}")
        };
        assert!(
            !cause.contains("usage-test-token") && !cause.contains("127.0.0.1"),
            "{cause}"
        );
    }
}

/// 취소를 먼저 켜 두어, 검사가 뚫려도 실제 서버로 요청이 나가지 않는다.
#[test]
fn only_the_exact_address_of_the_target_is_allowed() {
    let cancel = AtomicBool::new(true);
    let (codex, openrouter) = (Target::Codex, Target::OpenRouter);
    assert_eq!(codex.url(), "https://chatgpt.com/backend-api/wham/usage");
    assert_eq!(openrouter.url(), "https://openrouter.ai/api/v1/key");
    for target in [codex, openrouter] {
        assert_eq!(get(target, &auth(), &cancel), Err(UsageFail::Cancelled));
    }
    let blocked = [
        (codex, openrouter.url()),
        (openrouter, codex.url()),
        (codex, "https://chatgpt.com/backend-api/wham/usage/"),
        (codex, "https://chatgpt.com/backend-api/wham/usage?a=1"),
        (codex, "https://chatgpt.com/backend-api/codex/responses"),
        (codex, "http://chatgpt.com/backend-api/wham/usage"),
        (codex, "https://chatgpt.com:8443/backend-api/wham/usage"),
        (codex, "https://u@chatgpt.com/backend-api/wham/usage"),
        (codex, "http://localhost:1/"),
        (codex, "not a url"),
    ];
    for (target, url) in blocked {
        let UsageFail::Connect { cause } =
            get_at(target, url, &auth(), &cancel, LONG).expect_err(url)
        else {
            panic!("{url} was not blocked")
        };
        assert_eq!(cause, "address not allowed", "{url}");
    }
}

#[test]
fn generation_calls_cannot_reach_the_codex_usage_host() {
    let cancel = AtomicBool::new(true);
    for conn in &CONNS {
        let req = Request {
            conn,
            method: Method::POST,
            url: Target::Codex.url(),
            headers: &[],
            body: None,
            limit: 1024,
            deadline: LONG,
            cancel: &cancel,
            timing: Timing::PROD,
        };
        let out = client::fetch(&req).expect_err(conn.id);
        assert_eq!(out, HttpFail::Blocked, "{}", conn.id);
    }
}
