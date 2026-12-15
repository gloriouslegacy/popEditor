use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use super::*;
use crate::ai::http::fake_server::{FakeServer, Step};

const CODE: &str = "auth-code-7f3a";
const VERIFIER: &str = "verifier-9c1d-0123456789abcdefghijklmnopqrstuvwxyz";
const KEY: &str = "sk-or-v1-0123456789abcdef";
const LONG: Duration = Duration::from_secs(60);
const LOG_CHILD: &str = "POPEDITOR_AUTH_KEYS_LOG_CHILD";

/// 가짜 서버로 교환하고 받은 요청 원문도 돌려준다.
fn call(steps: Vec<Step>) -> (Result<String, ExchangeFail>, Vec<String>) {
    let server = FakeServer::start(steps);
    let cancel = AtomicBool::new(false);
    let out = exchange_at(&server.url("/"), CODE, VERIFIER, &cancel, LONG);
    (out, server.requests())
}

fn reply(body: &str) -> Result<String, ExchangeFail> {
    call(vec![Step::status(200).body(body)]).0
}

#[test]
fn ok_returns_key_and_sends_exactly_three_fields() {
    let (out, seen) = call(vec![
        Step::status(200).body(format!("{{\"key\":\"{KEY}\"}}"))
    ]);
    assert_eq!(out, Ok(KEY.to_owned()));
    assert_eq!(seen.len(), 1);
    let (head, body) = seen[0].split_once("\r\n\r\n").expect("head and body");
    let head = head.to_lowercase();
    assert!(head.starts_with("post / http/1.1\r\n"), "{head}");
    assert!(head.lines().any(|l| l == "content-type: application/json"));
    let sent: Value = serde_json::from_str(body).expect("json body");
    let want = json!({ "code": CODE, "code_verifier": VERIFIER, "code_challenge_method": "S256" });
    assert_eq!(sent, want);
}

#[test]
fn status_kinds_without_retry() {
    let cases = [
        (400, ExchangeFail::Refused),
        (403, ExchangeFail::Refused),
        (500, ExchangeFail::Busy),
        (502, ExchangeFail::Busy),
        (503, ExchangeFail::Busy),
        (529, ExchangeFail::Busy),
        (401, ExchangeFail::Status(401)),
        (404, ExchangeFail::Status(404)),
        (429, ExchangeFail::Status(429)),
        (302, ExchangeFail::Status(302)),
    ];
    for (status, want) in cases {
        let ok = Step::status(200).body(format!("{{\"key\":\"{KEY}\"}}"));
        let (out, seen) = call(vec![Step::status(status).body("{\"error\":1}"), ok]);
        assert_eq!(out, Err(want), "{status}");
        assert_eq!(seen.len(), 1, "{status} must not be retried");
    }
}

#[test]
fn bad_json_missing_key_or_bad_key_format() {
    let long = "k".repeat(KEY_MAX_CHARS);
    assert_eq!(reply(&format!("{{\"key\":\"{long}\"}}")), Ok(long.clone()));
    let bodies = [
        "not json".to_owned(),
        "[]".to_owned(),
        "{\"nokey\":\"x\"}".to_owned(),
        "{\"key\":5}".to_owned(),
        "{\"key\":\"\"}".to_owned(),
        format!("{{\"key\":\"{long}k\"}}"),
        "{\"key\":\"sk or\"}".to_owned(),
        "{\"key\":\"sk\\nor\"}".to_owned(),
        "{\"key\":\"sk-키\"}".to_owned(),
    ];
    for body in bodies {
        assert_eq!(reply(&body), Err(ExchangeFail::BadResponse), "{body}");
    }
}

#[test]
fn body_limit_is_64kib() {
    let head = "{\"key\":\"k\",\"pad\":\"";
    let at_limit = |n: usize| format!("{head}{}\"}}", "x".repeat(n - head.len() - 2));
    let max = limits::get().auth_exchange_max_bytes;
    assert_eq!(at_limit(max).len(), 64 << 10);
    assert_eq!(reply(&at_limit(max)), Ok("k".to_owned()));
    let over = reply(&at_limit(max + 1));
    assert_eq!(over, Err(ExchangeFail::BadResponse));
}

#[test]
fn cancel_and_deadline_stop_waiting() {
    let slow = || FakeServer::start(vec![Step::status(200).delay(Duration::from_secs(5))]);
    let server = slow();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let setter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::Relaxed);
    });
    let started = Instant::now();
    let out = exchange_at(&server.url("/"), CODE, VERIFIER, &cancel, LONG);
    setter.join().expect("setter");
    assert_eq!(out, Err(ExchangeFail::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(3));

    let server = slow();
    let short = Duration::from_millis(300);
    let out = exchange_at(
        &server.url("/"),
        CODE,
        VERIFIER,
        &AtomicBool::new(false),
        short,
    );
    let cause = "deadline exceeded".to_owned();
    assert_eq!(out, Err(ExchangeFail::Network { cause }));
}

/// 취소를 먼저 켜 두어, 검사가 뚫려도 실제 서버로 요청이 나가지 않는다.
#[test]
fn only_the_exact_exchange_address_is_allowed() {
    let cancel = AtomicBool::new(true);
    assert_eq!(URL, "https://openrouter.ai/api/v1/auth/keys");
    assert_eq!(limits::get().auth_exchange_deadline_secs, 15);
    let out = exchange_openrouter(CODE, VERIFIER, &cancel);
    assert_eq!(out, Err(ExchangeFail::Cancelled));
    for url in [
        "https://openrouter.ai/api/v1/auth/keys/",
        "https://openrouter.ai/api/v1/auth/keys?a=1",
        "https://openrouter.ai/api/v1/key",
        "http://openrouter.ai/api/v1/auth/keys",
        "https://openrouter.ai:8443/api/v1/auth/keys",
        "https://u@openrouter.ai/api/v1/auth/keys",
        "http://localhost:1/",
        "not a url",
    ] {
        let cause = "address not allowed".to_owned();
        let out = exchange_at(url, CODE, VERIFIER, &cancel, LONG);
        assert_eq!(out, Err(ExchangeFail::Network { cause }), "{url}");
    }
}

/// 로그는 자식 프로세스에서 모은다(생성 테스트가 이 바이너리의 로거를 이미 쓴다).
#[test]
fn log_has_no_code_verifier_or_key() {
    let out = std::process::Command::new(std::env::current_exe().expect("test exe"))
        .args([
            "--ignored",
            "--nocapture",
            "--exact",
            "ai::http::auth_keys::tests::log_child",
        ])
        .env(LOG_CHILD, "1")
        .output()
        .expect("run test exe");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
    let lines: Vec<_> = text.lines().filter(|l| l.starts_with("log:")).collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(
        lines.iter().all(|l| l.contains("conn=openrouter")),
        "{lines:?}"
    );
    for secret in [CODE, VERIFIER, KEY] {
        assert!(!text.contains(secret), "{secret} {text}");
    }
}

#[test]
#[ignore = "log_has_no_code_verifier_or_key 가 자식 프로세스로 실행한다"]
fn log_child() {
    if std::env::var(LOG_CHILD).is_err() {
        return;
    }
    struct StdoutLog;
    impl log::Log for StdoutLog {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, r: &log::Record) {
            if r.target() == "ai" {
                println!("\nlog:{} {}: {}", r.level(), r.target(), r.args());
            }
        }
        fn flush(&self) {}
    }
    log::set_logger(&StdoutLog).expect("only logger in the child");
    log::set_max_level(log::LevelFilter::Debug);
    let ok = format!("{{\"key\":\"{KEY}\"}}");
    assert_eq!(reply(&ok), Ok(KEY.to_owned()));
    let refused = call(vec![Step::status(400).body(format!("{CODE} {VERIFIER}"))]);
    assert_eq!(refused.0, Err(ExchangeFail::Refused));
    let bad = format!("{{\"key\":\"{KEY} \"}}");
    assert_eq!(reply(&bad), Err(ExchangeFail::BadResponse));
}
