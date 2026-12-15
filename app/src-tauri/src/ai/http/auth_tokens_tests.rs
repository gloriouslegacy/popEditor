use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use reqwest::Url;
use serde_json::json;

use super::*;
use crate::ai::http::fake_server::{FakeServer, Step};

const CODE: &str = "auth-code-7f3a";
const VERIFIER: &str = "verifier-9c1d-0123456789abcdefghijklmnopqrstuvwxyz";
const REDIRECT: &str = "http://127.0.0.1:1455/auth/callback";
const CLIENT: &str = "app_client-42";
const ACCESS: &str = "access-tok-a1b2c3";
const REFRESH: &str = "refresh-tok-d4e5f6";
const ID: &str = "id-tok-g7h8i9";
const LONG: Duration = Duration::from_secs(60);
const LOG_CHILD: &str = "POPEDITOR_AUTH_TOKENS_LOG_CHILD";

fn grant() -> [&'static str; 4] {
    [CODE, VERIFIER, REDIRECT, CLIENT]
}

fn ok_body() -> String {
    json!({ "access_token": ACCESS, "refresh_token": REFRESH, "id_token": ID, "expires_in": 3600 })
        .to_string()
}

/// 가짜 서버로 교환하고 받은 요청 원문도 돌려준다.
fn call(steps: Vec<Step>) -> (Result<TokenSet, TokenFail>, Vec<String>) {
    let server = FakeServer::start(steps);
    let out = exchange_at(&server.url("/"), grant(), &AtomicBool::new(false), LONG);
    (out, server.requests())
}

fn reply(body: &str) -> Result<TokenSet, TokenFail> {
    call(vec![Step::status(200).body(body)]).0
}

fn jwks(steps: Vec<Step>) -> (Result<Vec<u8>, TokenFail>, Vec<String>) {
    let server = FakeServer::start(steps);
    let out = jwks_at(&server.url("/"), &AtomicBool::new(false), LONG);
    (out, server.requests())
}

#[test]
fn ok_returns_tokens_and_sends_exact_form_fields() {
    let body = json!({
        "expires_in": 3600, "id_token": ID, "earliest_refresh_at": 1, "refresh_token": REFRESH, "access_token": ACCESS
    });
    let (out, seen) = call(vec![Step::status(200).body(body.to_string())]);
    let set = out.expect("tokens");
    assert_eq!(
        (&*set.access_token, &*set.refresh_token, &*set.id_token),
        (ACCESS, REFRESH, ID)
    );
    assert_eq!(set.expires_in, 3600);
    let shown = format!("{set:?}");
    assert!(
        [ACCESS, REFRESH, ID].iter().all(|t| !shown.contains(t)),
        "{shown}"
    );

    assert_eq!(seen.len(), 1);
    let (head, body) = seen[0].split_once("\r\n\r\n").expect("head and body");
    let head = head.to_lowercase();
    assert!(head.starts_with("post / http/1.1\r\n"), "{head}");
    let form_type = "content-type: application/x-www-form-urlencoded";
    assert!(head.lines().any(|l| l == form_type), "{head}");
    assert!(body.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A1455%2Fauth%2Fcallback"));
    let url = Url::parse(&format!("http://x/?{body}")).expect("form body");
    let sent: BTreeMap<String, String> = url.query_pairs().into_owned().collect();
    let want: BTreeMap<String, String> = [
        ("grant_type", "authorization_code"),
        ("code", CODE),
        ("redirect_uri", REDIRECT),
        ("client_id", CLIENT),
        ("code_verifier", VERIFIER),
        ("resource", "https://api.openai.com/v1"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    assert_eq!(sent, want);
    assert_eq!(body.matches('&').count(), 5, "{body}");
}

#[test]
fn form_escapes_everything_but_unreserved() {
    let out = form(&[("a b", "x&y=z+~-._é/")]);
    assert_eq!(out, "a%20b=x%26y%3Dz%2B~-._%C3%A9%2F");
    assert_eq!(form(&[("k", ""), ("j", "1")]), "k=&j=1");
}

#[test]
fn status_kinds_without_retry() {
    let cases = [
        (400, TokenFail::Refused),
        (401, TokenFail::Refused),
        (403, TokenFail::Refused),
        (500, TokenFail::Busy),
        (502, TokenFail::Busy),
        (503, TokenFail::Busy),
        (529, TokenFail::Busy),
        (302, TokenFail::Status(302)),
        (404, TokenFail::Status(404)),
        (429, TokenFail::Status(429)),
    ];
    for (status, want) in cases {
        let ok = Step::status(200).body(ok_body());
        let (out, seen) = call(vec![Step::status(status).body("{\"error\":1}"), ok]);
        assert_eq!(out, Err(want), "{status}");
        assert_eq!(seen.len(), 1, "{status} must not be retried");
    }
}

#[test]
fn missing_or_malformed_fields_are_bad_response() {
    let with = |name: &str, value: Value| {
        let mut v: Value = serde_json::from_str(&ok_body()).expect("json");
        v[name] = value;
        v.to_string()
    };
    let without = |name: &str| {
        let mut v: Value = serde_json::from_str(&ok_body()).expect("json");
        v.as_object_mut().expect("object").remove(name);
        v.to_string()
    };
    let max = "t".repeat(limits::get().oauth_token_max_bytes);
    for name in ["access_token", "refresh_token", "id_token"] {
        assert!(reply(&with(name, json!(max))).is_ok(), "{name} at 16KiB");
        let bad = [
            without(name),
            with(name, json!("")),
            with(name, json!(5)),
            with(name, Value::Null),
            with(name, json!(format!("{max}t"))),
            with(name, json!("to ken")),
            with(name, json!("to\nken")),
            with(name, json!("토큰")),
        ];
        for body in bad {
            assert_eq!(reply(&body), Err(TokenFail::BadResponse), "{name}");
        }
    }
    let expires = [
        without("expires_in"),
        with("expires_in", json!(0)),
        with("expires_in", json!(-1)),
        with("expires_in", json!(3600.5)),
        with("expires_in", json!("3600")),
    ];
    for body in expires.into_iter().chain(["not json".into(), "[]".into()]) {
        assert_eq!(reply(&body), Err(TokenFail::BadResponse), "{body}");
    }
}

#[test]
fn expires_in_bounds_come_from_limits() {
    let max = limits::get().oauth_expires_max_secs;
    assert_eq!(max, 86400);
    let body = |secs: u64| ok_body().replace("3600", &secs.to_string());
    assert_eq!(reply(&body(1)).map(|s| s.expires_in), Ok(1));
    assert_eq!(reply(&body(max)).map(|s| s.expires_in), Ok(max));
    for secs in [0, max + 1, u64::MAX] {
        assert_eq!(reply(&body(secs)), Err(TokenFail::BadResponse), "{secs}");
    }
}

#[test]
fn body_limit_is_64kib() {
    let base = ok_body();
    let head = format!("{},\"pad\":\"", &base[..base.len() - 1]);
    let at_limit = |n: usize| format!("{head}{}\"}}", "x".repeat(n - head.len() - 2));
    let max = limits::get().auth_exchange_max_bytes;
    assert_eq!(at_limit(max).len(), 64 << 10);
    assert!(reply(&at_limit(max)).is_ok());
    assert_eq!(reply(&at_limit(max + 1)), Err(TokenFail::BadResponse));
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
    let out = exchange_at(&server.url("/"), grant(), &cancel, LONG);
    setter.join().expect("setter");
    assert_eq!(out, Err(TokenFail::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(3));

    let short = Duration::from_millis(300);
    let cause = "deadline exceeded".to_owned();
    let server = slow();
    let out = exchange_at(&server.url("/"), grant(), &AtomicBool::new(false), short);
    assert_eq!(
        out,
        Err(TokenFail::Network {
            cause: cause.clone()
        })
    );
    let server = slow();
    let out = jwks_at(&server.url("/"), &AtomicBool::new(false), short);
    assert_eq!(out, Err(TokenFail::Network { cause }));
}

/// 취소를 먼저 켜 두어, 검사가 뚫려도 실제 서버로 요청이 나가지 않는다.
#[test]
fn only_the_exact_addresses_are_allowed() {
    let cancel = AtomicBool::new(true);
    assert_eq!(
        TOKEN_URL,
        "https://auth.openai.com/api/accounts/oauth/token"
    );
    assert_eq!(JWKS_URL, "https://auth.openai.com/.well-known/jwks.json");
    assert_eq!(limits::get().auth_exchange_deadline_secs, 15);
    let out = exchange_chatgpt(CODE, VERIFIER, REDIRECT, CLIENT, &cancel);
    assert_eq!(out, Err(TokenFail::Cancelled));
    assert_eq!(fetch_openai_jwks(&cancel), Err(TokenFail::Cancelled));
    let blocked = || {
        Err(TokenFail::Network {
            cause: "address not allowed".to_owned(),
        })
    };
    for url in [
        "https://auth.openai.com/api/accounts/oauth/token/",
        "https://auth.openai.com/api/accounts/oauth/token?a=1",
        "https://auth.openai.com/api/accounts/oauth/revoke",
        "https://auth.openai.com/.well-known/jwks.json",
        "http://auth.openai.com/api/accounts/oauth/token",
        "https://auth.openai.com:8443/api/accounts/oauth/token",
        "https://u@auth.openai.com/api/accounts/oauth/token",
        "https://api.openai.com/api/accounts/oauth/token",
        "http://localhost:1/",
        "not a url",
    ] {
        let out = exchange_at(url, grant(), &cancel, LONG).map(|_| ());
        assert_eq!(out, blocked(), "{url}");
    }
    for url in [
        "https://auth.openai.com/.well-known/jwks.json/",
        "https://auth.openai.com/.well-known/jwks.json?a=1",
        "https://auth.openai.com/api/accounts/oauth/token",
        "http://auth.openai.com/.well-known/jwks.json",
        "https://auth.openai.com:8443/.well-known/jwks.json",
        "https://api.openai.com/.well-known/jwks.json",
    ] {
        let out = jwks_at(url, &cancel, LONG).map(|_| ());
        assert_eq!(out, blocked(), "{url}");
    }
}

#[test]
fn jwks_returns_body_bytes_up_to_limit() {
    let keys = "{\"keys\":[{\"kty\":\"RSA\",\"kid\":\"k1\"}]}";
    let (out, seen) = jwks(vec![Step::status(200).body(keys)]);
    assert_eq!(out, Ok(keys.as_bytes().to_vec()));
    assert_eq!(seen.len(), 1);
    let (head, body) = seen[0].split_once("\r\n\r\n").expect("head and body");
    assert!(
        head.to_lowercase().starts_with("get / http/1.1\r\n"),
        "{head}"
    );
    assert!(body.is_empty(), "{body}");

    let max = limits::get().jwks_max_bytes;
    assert_eq!(max, 64 << 10);
    let at_limit = vec![b'x'; max];
    assert_eq!(
        jwks(vec![Step::status(200).body(at_limit.clone())]).0,
        Ok(at_limit)
    );
    let over = jwks(vec![Step::status(200).body(vec![b'x'; max + 1])]).0;
    assert_eq!(over, Err(TokenFail::BadResponse));
    for (status, want) in [(500, TokenFail::Busy), (302, TokenFail::Status(302))] {
        let (out, seen) = jwks(vec![Step::status(status), Step::status(200).body(keys)]);
        assert_eq!(out, Err(want), "{status}");
        assert_eq!(seen.len(), 1, "{status} must not be retried");
    }
}

/// 로그는 자식 프로세스에서 모은다(생성 테스트가 이 바이너리의 로거를 이미 쓴다).
#[test]
fn log_has_no_code_verifier_or_tokens() {
    let out = std::process::Command::new(std::env::current_exe().expect("test exe"))
        .args([
            "--ignored",
            "--nocapture",
            "--exact",
            "ai::http::auth_tokens::tests::log_child",
        ])
        .env(LOG_CHILD, "1")
        .output()
        .expect("run test exe");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
    let lines: Vec<_> = text.lines().filter(|l| l.starts_with("log:")).collect();
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(
        lines.iter().all(|l| l.contains("conn=chatgpt")),
        "{lines:?}"
    );
    for secret in [CODE, VERIFIER, ACCESS, REFRESH, ID] {
        assert!(!text.contains(secret), "{secret} {text}");
    }
}

#[test]
#[ignore = "log_has_no_code_verifier_or_tokens 가 자식 프로세스로 실행한다"]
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
    assert!(reply(&ok_body()).is_ok());
    let refused = call(vec![Step::status(400).body(format!("{CODE} {VERIFIER}"))]);
    assert_eq!(refused.0, Err(TokenFail::Refused));
    let bad = ok_body().replace(ACCESS, &format!("{ACCESS} "));
    assert_eq!(reply(&bad), Err(TokenFail::BadResponse));
    assert!(jwks(vec![Step::status(200).body(ID)]).0.is_ok());
}
