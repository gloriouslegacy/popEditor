use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
use reqwest::Method;

use super::*;
use crate::ai::conn::CONNS;
use crate::ai::http::classify::{app_error, UNKNOWN_DETAIL};
use crate::ai::http::fake_server::{FakeServer, Step};
use crate::error::{self, AppError, ErrorCode};
use crate::redact;

const FAST: Timing = Timing {
    connect: Duration::from_secs(1),
    backoff: [Duration::from_millis(1), Duration::from_millis(2)],
    second: Duration::from_millis(1),
    tick: Duration::from_millis(10),
};

fn conn(id: &str) -> &'static Conn {
    CONNS.iter().find(|c| c.id == id).expect("conn id")
}

fn req<'a>(id: &str, url: &'a str, cancel: &'a AtomicBool) -> Request<'a> {
    Request {
        conn: conn(id),
        method: Method::GET,
        url,
        headers: &[],
        body: None,
        limit: 1024,
        deadline: Duration::from_secs(5),
        cancel,
        timing: FAST,
    }
}

/// 시나리오 하나를 가짜 서버로 돌린다(anthropic 연결, 빠른 시간).
fn run(steps: Vec<Step>) -> (Result<Reply, HttpFail>, usize) {
    let server = FakeServer::start(steps);
    let url = server.url("/v1/x");
    let cancel = AtomicBool::new(false);
    let out = fetch(&req("anthropic", &url, &cancel));
    (out, server.requests().len())
}

fn fail(steps: Vec<Step>) -> HttpFail {
    run(steps).0.expect_err("must fail")
}

fn closed_port_url() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    format!("http://127.0.0.1:{port}/")
}

fn provider(id: &str) -> (&'static str, &'static str) {
    ("provider", error::text(conn(id).label_key))
}

#[test]
fn ok_body_and_request_sent() {
    let server = FakeServer::start(vec![Step::status(200).body("hello")]);
    let url = server.url("/v1/messages?beta=1");
    let cancel = AtomicBool::new(false);
    let headers = [("x-api-key", "k-test".to_owned())];
    let mut r = req("anthropic", &url, &cancel);
    r.method = Method::POST;
    r.headers = &headers;
    r.body = Some(b"{\"a\":1}");
    let reply = fetch(&r).expect("ok");
    assert_eq!((reply.status, reply.body.as_slice()), (200, &b"hello"[..]));
    let seen = server.requests();
    assert!(
        seen[0].starts_with("POST /v1/messages?beta=1 "),
        "{}",
        seen[0]
    );
    assert!(seen[0].contains("x-api-key: k-test"), "{}", seen[0]);
    assert!(seen[0].ends_with("{\"a\":1}"), "{}", seen[0]);
}

#[test]
fn t12_2_status_and_connect_failures_map_to_codes() {
    let limit = vec![Step::status(429); 3];
    assert_eq!(fail(vec![Step::status(401)]), HttpFail::Auth);
    assert_eq!(fail(vec![Step::status(403)]), HttpFail::Auth);
    assert_eq!(fail(limit), HttpFail::Limit);
    assert_eq!(fail(vec![Step::status(500)]), HttpFail::Busy);
    assert_eq!(fail(vec![Step::status(502)]), HttpFail::Busy);
    assert!(matches!(
        fail(vec![Step::drop_conn()]),
        HttpFail::Network { .. }
    ));

    let url = closed_port_url();
    let cancel = AtomicBool::new(false);
    let refused = fetch(&req("anthropic", &url, &cancel)).expect_err("refused");
    let HttpFail::Network { cause } = &refused else {
        panic!("{refused:?}")
    };
    assert!(!cause.contains("127.0.0.1:"), "url leaked: {cause}");

    let (key, login) = (conn("anthropic"), conn("openrouter"));
    let busy = AppError::new(ErrorCode::AiBusy, &[provider("anthropic")]);
    assert_eq!(
        app_error(&HttpFail::Auth, key),
        AppError::new(ErrorCode::Key, &[provider("anthropic")])
    );
    assert_eq!(
        app_error(&HttpFail::Auth, conn("chatgpt")),
        AppError::new(ErrorCode::Login, &[provider("chatgpt")])
    );
    assert_eq!(
        app_error(&HttpFail::Auth, login),
        AppError::new(ErrorCode::Login, &[provider("openrouter")])
    );
    assert_eq!(
        app_error(&HttpFail::Limit, key),
        AppError::new(ErrorCode::Limit, &[provider("anthropic")])
    );
    assert_eq!(app_error(&HttpFail::Busy, key), busy);
    assert_eq!(
        app_error(&refused, key),
        AppError::new(ErrorCode::Network, &[])
    );
    assert!(app_error(&refused, key).cause().is_some());
}

#[test]
fn other_failures_map_to_codes() {
    let key = conn("google");
    let p = provider("google");
    assert!(!p.1.starts_with("L_CONN_"), "label text missing: {}", p.1);
    assert_eq!(
        app_error(&HttpFail::Timeout, key),
        AppError::new(ErrorCode::Timeout, &[p])
    );
    assert_eq!(
        app_error(&HttpFail::TooLarge, key),
        AppError::new(ErrorCode::BadResponse, &[p])
    );
    assert_eq!(
        app_error(&HttpFail::Cancelled, key),
        AppError::new(ErrorCode::Cancelled, &[])
    );
    assert_eq!(
        app_error(&HttpFail::Blocked, key),
        AppError::new(ErrorCode::Network, &[])
    );
}

#[test]
fn t12_3_429_retried_twice_then_ok_or_limit() {
    let steps = vec![
        Step::status(429),
        Step::status(429),
        Step::status(200).body("ok"),
    ];
    let (out, hits) = run(steps);
    assert_eq!(out.expect("third try ok").body, b"ok");
    assert_eq!(hits, 3);
    let (out, hits) = run(vec![Step::status(429); 4]);
    assert_eq!(out.expect_err("limit"), HttpFail::Limit);
    assert_eq!(hits, 3, "at most 2 retries");
}

#[test]
fn t12_3_retry_after_capped_at_20_seconds() {
    let t = Timing::PROD;
    let wait = |v: Option<&str>, retry| {
        let mut h = HeaderMap::new();
        if let Some(v) = v {
            h.insert(RETRY_AFTER, HeaderValue::from_str(v).expect("value"));
        }
        retry_wait(&t, retry, &h)
    };
    assert_eq!(wait(None, 0), Duration::from_secs(2));
    assert_eq!(wait(None, 1), Duration::from_secs(5));
    assert_eq!(wait(Some("3"), 0), Duration::from_secs(3));
    assert_eq!(wait(Some("60"), 0), Duration::from_secs(20));
    assert_eq!(
        wait(Some("Wed, 21 Oct 2026 07:28:00 GMT"), 1),
        Duration::from_secs(5)
    );

    // 1초 = 10ms 로 줄여 실제 대기로 확인: 상한이 없으면 100초 → 1000ms.
    let server = FakeServer::start(vec![
        Step::status(429).header("Retry-After", "100"),
        Step::status(200),
    ]);
    let url = server.url("/");
    let cancel = AtomicBool::new(false);
    let mut r = req("anthropic", &url, &cancel);
    r.timing.second = Duration::from_millis(10);
    let started = Instant::now();
    fetch(&r).expect("ok after wait");
    let ms = started.elapsed().as_millis();
    assert!((200..800).contains(&ms), "waited {ms}ms");
}

#[test]
fn t12_18_503_and_529_retried() {
    for status in [503, 529] {
        let steps = vec![Step::status(status), Step::status(200).body("ok")];
        let (out, hits) = run(steps);
        assert_eq!((out.expect("retry ok").body, hits), (b"ok".to_vec(), 2));
        let (out, hits) = run(vec![Step::status(status); 3]);
        assert_eq!((out.expect_err("busy"), hits), (HttpFail::Busy, 3));
    }
    let (_, hits) = run(vec![Step::status(500), Step::status(200)]);
    assert_eq!(hits, 1, "500 is not retried");
}

#[test]
fn t12_19_other_status_first_line_500_chars_redacted() {
    let key = format!("sk-ant-http-{}", "q".repeat(24));
    redact::register_secret(&key);
    let body = format!("\n  bad request {key} here  \nsecond line");
    let HttpFail::Other { detail } = fail(vec![Step::status(400).body(body)]) else {
        panic!("not Other")
    };
    assert!(detail.starts_with("bad request "), "{detail}");
    assert!(
        !detail.contains(&key) && !detail.contains("second"),
        "{detail}"
    );
    assert!(
        detail.ends_with(&format!("{} here", redact::mask(&key))),
        "{detail}"
    );

    let long = "가".repeat(9000);
    let HttpFail::Other { detail } = fail(vec![Step::status(418).body(long)]) else {
        panic!("not Other")
    };
    assert_eq!(
        detail.chars().count(),
        500,
        "cut at 500 even past the 8KiB read"
    );

    let empty = fail(vec![Step::status(404)]);
    assert_eq!(
        empty,
        HttpFail::Other {
            detail: UNKNOWN_DETAIL.to_owned()
        }
    );
    let p = provider("openai");
    let want = AppError::new(ErrorCode::Cli, &[p, ("detail", UNKNOWN_DETAIL)]);
    assert_eq!(app_error(&empty, conn("openai")), want);
}

/// 다른 스레드가 200ms 뒤 취소 플래그를 켠다.
fn cancel_after_200ms(steps: Vec<Step>, timing: Timing) -> (HttpFail, Duration) {
    let server = FakeServer::start(steps);
    let url = server.url("/");
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let setter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::Relaxed);
    });
    let mut r = req("anthropic", &url, &cancel);
    r.timing = timing;
    r.deadline = Duration::from_secs(60);
    let started = Instant::now();
    let out = fetch(&r).expect_err("cancelled");
    setter.join().expect("setter");
    (out, started.elapsed())
}

#[test]
fn cancel_within_one_second_while_waiting_for_head_body_and_retry() {
    let slow_head = vec![Step::status(200).delay(Duration::from_secs(5))];
    let slow_body = vec![Step::status(200)
        .body("x".repeat(50))
        .chunks(1, Duration::from_millis(500))];
    let long_retry = vec![
        Step::status(429).header("Retry-After", "20"),
        Step::status(200),
    ];
    for steps in [slow_head, slow_body, long_retry] {
        let (out, took) = cancel_after_200ms(steps, Timing::PROD);
        assert_eq!(out, HttpFail::Cancelled);
        assert!(took < Duration::from_secs(1), "took {took:?}");
    }
}

#[test]
fn deadline_covers_wait_and_maps_to_timeout() {
    let server = FakeServer::start(vec![Step::status(200).delay(Duration::from_secs(3))]);
    let url = server.url("/");
    let cancel = AtomicBool::new(false);
    let mut r = req("anthropic", &url, &cancel);
    r.deadline = Duration::from_millis(300);
    let started = Instant::now();
    assert_eq!(fetch(&r).expect_err("timeout"), HttpFail::Timeout);
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn connect_timeout_is_10_seconds_and_refusal_is_network() {
    assert_eq!(Timing::PROD.connect, Duration::from_secs(10));
    assert_eq!(Timing::PROD.tick, Duration::from_millis(100));
    let url = closed_port_url();
    let cancel = AtomicBool::new(false);
    let out = fetch(&req("openrouter", &url, &cancel)).expect_err("refused");
    assert!(matches!(out, HttpFail::Network { .. }), "{out:?}");
}

#[test]
fn body_over_limit_rejected() {
    let server = FakeServer::start(vec![Step::status(200)
        .body("y".repeat(2000))
        .chunks(300, Duration::ZERO)]);
    let url = server.url("/");
    let cancel = AtomicBool::new(false);
    assert_eq!(
        fetch(&req("anthropic", &url, &cancel)).expect_err("too large"),
        HttpFail::TooLarge
    );

    let mut seen = Vec::new();
    let server = FakeServer::start(vec![Step::status(200).body("z".repeat(2000))]);
    let url = server.url("/");
    let out = stream_lines(&req("anthropic", &url, &cancel), &mut |l| {
        seen.push(l.len());
        Ok(())
    });
    assert_eq!(out, Err(HttpFail::TooLarge));
    assert!(seen.iter().sum::<usize>() <= 1024, "{seen:?}");
}

#[test]
fn host_outside_allow_list_rejected_without_request() {
    let blocked = [
        ("anthropic", "https://example.com/v1"),
        ("anthropic", "https://api.openai.com/v1"),
        ("anthropic", "http://api.anthropic.com/v1"),
        ("anthropic", "ftp://api.anthropic.com/"),
        ("anthropic", "https://user:pw@api.anthropic.com/"),
        ("anthropic", "https://api.anthropic.com:8443/v1"),
        ("anthropic", "https://api.anthropic.com:80/v1"),
        ("claude", "https://api.anthropic.com/"),
        ("openai", "http://localhost:1/"),
        ("openai", "not a url"),
    ];
    let cancel = AtomicBool::new(false);
    for (id, url) in blocked {
        assert_eq!(
            fetch(&req(id, url, &cancel)).expect_err(url),
            HttpFail::Blocked,
            "{id} {url}"
        );
    }
    assert!(allowed_url(conn("anthropic"), "https://api.anthropic.com/v1/messages").is_ok());
    assert!(allowed_url(conn("anthropic"), "https://api.anthropic.com:443/v1").is_ok());
    assert!(allowed_url(conn("chatgpt"), "https://auth.openai.com/oauth/token").is_ok());
    assert!(allowed_url(
        conn("google"),
        "https://GENERATIVELANGUAGE.googleapis.com/v1"
    )
    .is_ok());
}

#[test]
fn stream_lines_split_across_chunks() {
    let server = FakeServer::start(vec![Step::status(200)
        .body("data: a\r\n\r\ndata: bb\nlast")
        .chunks(3, Duration::from_millis(1))]);
    let url = server.url("/");
    let cancel = AtomicBool::new(false);
    let mut lines = Vec::new();
    let status = stream_lines(&req("openrouter", &url, &cancel), &mut |l| {
        lines.push(String::from_utf8_lossy(l).into_owned());
        Ok(())
    });
    assert_eq!(status, Ok(200));
    assert_eq!(lines, ["data: a", "", "data: bb", "last"]);
}

/// 가짜 서버 본문을 줄로 모은다(본문 상한 1MiB).
fn collect_lines(step: Step) -> (Result<u16, HttpFail>, Vec<Vec<u8>>) {
    let server = FakeServer::start(vec![step]);
    let url = server.url("/");
    let cancel = AtomicBool::new(false);
    let mut r = req("anthropic", &url, &cancel);
    r.limit = 1 << 20;
    let mut lines = Vec::new();
    let out = stream_lines(&r, &mut |l| {
        lines.push(l.to_vec());
        Ok(())
    });
    (out, lines)
}

#[test]
fn stream_line_over_64kib_rejected_as_bad_response() {
    let max = popeditor_core::limits::get().sse_event_max_bytes;
    let mut body = vec![b'a'; max];
    body.extend_from_slice(b"\r\nok\n");
    let (out, lines) = collect_lines(Step::status(200).body(body));
    assert_eq!(out, Ok(200));
    assert_eq!(lines.iter().map(Vec::len).collect::<Vec<_>>(), [max, 2]);

    for tail in [&b"\nok\n"[..], b""] {
        let mut body = vec![b'b'; max + 1];
        body.extend_from_slice(tail);
        let (out, lines) = collect_lines(Step::status(200).body(body).chunks(4096, Duration::ZERO));
        assert_eq!(out, Err(HttpFail::TooLarge));
        assert!(lines.is_empty(), "{}", lines.len());
    }
    assert_eq!(
        app_error(&HttpFail::TooLarge, conn("anthropic")),
        AppError::new(ErrorCode::BadResponse, &[provider("anthropic")])
    );
}

#[test]
fn stream_lines_same_when_chunks_are_one_byte() {
    let body = "event: a\r\ndata: {\"x\":1}\r\n\r\n: ping\ndata: \u{d55c}\u{ae00}\n\nlast";
    let (whole, whole_lines) = collect_lines(Step::status(200).body(body));
    let (split, split_lines) =
        collect_lines(Step::status(200).body(body).chunks(1, Duration::ZERO));
    assert_eq!((whole, split), (Ok(200), Ok(200)));
    assert_eq!(whole_lines.len(), 7);
    assert_eq!(whole_lines, split_lines);
}

#[test]
fn stream_lines_stops_when_callback_fails() {
    let server = FakeServer::start(vec![Step::status(200).body("a\nb\nc\n")]);
    let url = server.url("/");
    let cancel = AtomicBool::new(false);
    let mut seen = 0;
    let out = stream_lines(&req("anthropic", &url, &cancel), &mut |_| {
        seen += 1;
        Err(HttpFail::TooLarge)
    });
    assert_eq!((out, seen), (Err(HttpFail::TooLarge), 1));
}

#[test]
fn request_id_cut_and_sanitised() {
    let mut h = HeaderMap::new();
    assert_eq!(request_id(&h), "-");
    h.insert(
        "x-request-id",
        HeaderValue::from_static("req_01 ab=cdEFGH-99"),
    );
    assert_eq!(request_id(&h), "req_01ab");
}
