use std::time::Instant;

use super::*;
use crate::ai::conn::{Transport, CONNS};
use crate::ai::http::fake_server::{FakeServer, Step};

const KEY: &str = "models-test-key";
const LONG: Duration = Duration::from_secs(60);
const FAST: Timing = Timing {
    connect: Duration::from_secs(5),
    backoff: [Duration::from_millis(10); 2],
    second: Duration::from_millis(10),
    tick: Duration::from_millis(10),
};

fn conn(id: &str) -> &'static Conn {
    CONNS.iter().find(|c| c.id == id).expect(id)
}

/// 가짜 서버로 한 번 조회한다. 받은 요청 원문(소문자)도 돌려준다.
fn call(id: &str, path: &str, steps: Vec<Step>) -> (Result<Vec<String>, ModelsFail>, Vec<String>) {
    call_within(id, path, steps, LONG)
}

fn call_within(
    id: &str,
    path: &str,
    steps: Vec<Step>,
    deadline: Duration,
) -> (Result<Vec<String>, ModelsFail>, Vec<String>) {
    let server = FakeServer::start(steps);
    let cancel = AtomicBool::new(false);
    let url = server.url(path);
    let out = fetch_at(conn(id), Some(&url), KEY, &cancel, FAST, deadline);
    let seen = server.requests().iter().map(|r| r.to_lowercase()).collect();
    (out, seen)
}

fn ok(body: &str) -> Vec<Step> {
    vec![Step::status(200).body(body)]
}

fn ids(list: &[&str]) -> Result<Vec<String>, ModelsFail> {
    Ok(list.iter().map(|s| (*s).to_owned()).collect())
}

/// 요청 줄과 머리 줄(정확히 한 번씩)을 확인한다.
fn assert_request(seen: &[String], line: &str, headers: &[&str]) {
    assert_eq!(seen.len(), 1, "next page must not be followed");
    let head = &seen[0];
    assert!(head.starts_with(line), "{head}");
    let agent = format!("user-agent: popeditor/{}", env!("CARGO_PKG_VERSION"));
    for want in [agent.as_str(), "accept: application/json"]
        .iter()
        .chain(headers)
    {
        assert_eq!(head.lines().filter(|l| l == want).count(), 1, "{want}");
    }
}

#[test]
fn anthropic_ids_with_key_and_version_headers() {
    let body = r#"{"data":[{"id":"claude-a","type":"model"},{"id":"claude-b"}],"has_more":true,"last_id":"claude-b"}"#;
    let (out, seen) = call("anthropic", "/v1/models?limit=500", ok(body));
    assert_eq!(out, ids(&["claude-a", "claude-b"]));
    let line = "get /v1/models?limit=500 http/1.1\r\n";
    let key = format!("x-api-key: {KEY}");
    assert_request(&seen, line, &[&key, "anthropic-version: 2023-06-01"]);
}

#[test]
fn openai_ids_with_bearer() {
    let body = r#"{"object":"list","data":[{"id":"gpt-x","object":"model"},{"id":"whisper-1"}]}"#;
    let (out, seen) = call("openai", "/v1/models", ok(body));
    assert_eq!(out, ids(&["gpt-x", "whisper-1"]));
    let auth = format!("authorization: bearer {KEY}");
    assert_request(&seen, "get /v1/models http/1.1\r\n", &[&auth]);
}

#[test]
fn google_keeps_generate_content_and_drops_prefix() {
    let body = r#"{"models":[
        {"name":"models/gemini-a","supportedGenerationMethods":["generateContent","countTokens"]},
        {"name":"models/embed-b","supportedGenerationMethods":["embedContent"]},
        {"name":"models/old-c"},
        {"name":"models/gemini-d","supportedGenerationMethods":["generateContent"]}
    ],"nextPageToken":"next"}"#;
    let path = "/v1beta/models?pageSize=500";
    let (out, seen) = call("google", path, ok(body));
    assert_eq!(out, ids(&["gemini-a", "gemini-d"]));
    let key = format!("x-goog-api-key: {KEY}");
    assert_request(
        &seen,
        "get /v1beta/models?pagesize=500 http/1.1\r\n",
        &[&key],
    );
}

#[test]
fn openrouter_keeps_free_only_without_auth_header() {
    let body = r#"{"data":[
        {"id":"free/a","pricing":{"prompt":"0","completion":"0"}},
        {"id":"paid/b","pricing":{"prompt":"0","completion":"0.000002"}},
        {"id":"openrouter/auto","pricing":{"prompt":"-1","completion":"-1"}},
        {"id":"number/c","pricing":{"prompt":0,"completion":0}},
        {"id":"none/d"},
        {"id":"free/e","pricing":{"prompt":"0","completion":"0","image":"0.1"}}
    ]}"#;
    let (out, seen) = call("openrouter", "/api/v1/models", ok(body));
    assert_eq!(out, ids(&["free/a", "free/e"]));
    assert_request(&seen, "get /api/v1/models http/1.1\r\n", &[]);
    assert!(!seen[0].contains(KEY), "{}", seen[0]);
    assert!(!seen[0].contains("authorization:") && !seen[0].contains("x-api-key:"));
}

fn list_of(n: usize) -> String {
    let items: Vec<String> = (0..n).map(|i| format!(r#"{{"id":"m{i}"}}"#)).collect();
    format!(r#"{{"data":[{}]}}"#, items.join(","))
}

#[test]
fn item_count_over_limit_is_an_error() {
    let l = limits::get();
    let cases = [
        ("openai", "/v1/models", l.model_list_max_items),
        (
            "openrouter",
            "/api/v1/models",
            l.open_router_model_list_max_items,
        ),
    ];
    assert_eq!((cases[0].2, cases[1].2), (500, 2000));
    for (id, path, max) in cases {
        let at = call(id, path, ok(&list_of(max))).0.expect("at limit");
        assert_eq!(at.len(), if id == "openai" { max } else { 0 });
        let over = call(id, path, ok(&list_of(max + 1))).0;
        assert_eq!(over, Err(ModelsFail::TooMany), "{id}");
    }
}

#[test]
fn body_bytes_over_limit_is_an_error() {
    let l = limits::get();
    let cases = [
        ("anthropic", "/v1/models", l.model_list_max_bytes),
        (
            "openrouter",
            "/api/v1/models",
            l.open_router_model_list_max_bytes,
        ),
    ];
    assert_eq!((cases[0].2, cases[1].2), (1 << 20, 4 << 20));
    for (id, path, max) in cases {
        let json = r#"{"data":[{"id":"m"}]}"#;
        let padded = |n: usize| format!("{json}{}", " ".repeat(n - json.len()));
        assert!(call(id, path, ok(&padded(max))).0.is_ok(), "{id} at limit");
        let over = call(id, path, ok(&padded(max + 1))).0;
        assert_eq!(over, Err(ModelsFail::TooLarge), "{id}");
    }
}

#[test]
fn status_kinds() {
    let three = |s: u16| vec![Step::status(s); 3];
    let cases = [
        (vec![Step::status(401)], ModelsFail::Refused),
        (vec![Step::status(403)], ModelsFail::Refused),
        (three(429), ModelsFail::Limited),
        (vec![Step::status(500)], ModelsFail::Busy),
        (three(503), ModelsFail::Busy),
        (vec![Step::status(404)], ModelsFail::Status),
    ];
    for (steps, want) in cases {
        let steps = steps.into_iter().map(|s| s.body("secret body")).collect();
        assert_eq!(call("openai", "/v1/models", steps).0, Err(want));
    }
}

#[test]
fn redirect_is_not_followed() {
    let other = FakeServer::start(vec![Step::status(200).body(list_of(1))]);
    for status in [301, 302, 307, 308] {
        let step = Step::status(status).header("Location", &other.url("/v1/models"));
        let out = call("anthropic", "/v1/models", vec![step]).0;
        assert_eq!(out, Err(ModelsFail::Status), "{status}");
    }
    assert!(other.requests().is_empty());
}

#[test]
fn deadline_is_an_error() {
    let slow = Step::status(200)
        .body(list_of(1))
        .delay(Duration::from_secs(5));
    let started = Instant::now();
    let out = call_within("google", "/", vec![slow], Duration::from_millis(300)).0;
    assert_eq!(out, Err(ModelsFail::Timeout));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn connect_failure_cause_has_no_url_or_key() {
    let (out, _) = call("anthropic", "/v1/models", vec![Step::drop_conn()]);
    let Err(ModelsFail::Connect { cause }) = &out else {
        panic!("{out:?}")
    };
    assert!(
        !cause.contains(KEY) && !cause.contains("127.0.0.1"),
        "{cause}"
    );
}

#[test]
fn bad_shapes_are_format_errors() {
    let cases = [
        ("openai", "not json"),
        ("openai", r#"{"data":{}}"#),
        ("openai", r#"{"models":[]}"#),
        ("openai", r#"{"data":[{"id":"a"},{"name":"b"}]}"#),
        ("anthropic", r#"{"data":[{"id":7}]}"#),
        ("google", r#"{"models":[{"name":"gemini-a"}]}"#),
        (
            "openrouter",
            r#"{"data":[{"pricing":{"prompt":"0","completion":"0"}}]}"#,
        ),
    ];
    for (id, body) in cases {
        let out = call(id, "/", ok(body)).0;
        assert!(
            matches!(out, Err(ModelsFail::Format(_))),
            "{id} {body}: {out:?}"
        );
    }
    assert_eq!(call("google", "/", ok(r#"{"models":[]}"#)).0, ids(&[]));
}

/// 취소를 먼저 켜 두어 실제 서버로 요청이 나가지 않는다. Cancelled 면 허용 목록 검사는 통과한 것이다.
#[test]
fn production_addresses_pass_the_allow_list() {
    let cancel = AtomicBool::new(true);
    for id in ["anthropic", "openai", "google", "openrouter"] {
        assert_eq!(
            fetch(conn(id), KEY, &cancel),
            Err(ModelsFail::Cancelled),
            "{id}"
        );
    }
    let urls = [
        Dialect::Anthropic,
        Dialect::OpenAi,
        Dialect::Gemini,
        Dialect::OpenRouter,
    ]
    .map(url);
    assert_eq!(
        urls,
        [
            "https://api.anthropic.com/v1/models?limit=500",
            "https://api.openai.com/v1/models",
            "https://generativelanguage.googleapis.com/v1beta/models?pageSize=500",
            "https://openrouter.ai/api/v1/models",
        ]
    );
}

/// 상한보다 크게 요청하면 정상 서버가 상한 넘게 돌려줘 TooMany 가 된다.
#[test]
fn page_size_query_does_not_exceed_item_limit() {
    let max = limits::get().model_list_max_items;
    for dialect in [Dialect::Anthropic, Dialect::Gemini] {
        let (_, size) = url(dialect).rsplit_once('=').expect("page size");
        assert!(size.parse::<usize>().expect("number") <= max, "{size}");
    }
}

#[test]
fn cli_connections_send_nothing() {
    let cancel = AtomicBool::new(false);
    for c in CONNS.iter().filter(|c| c.transport == Transport::Cli) {
        assert_eq!(
            fetch(c, KEY, &cancel),
            Err(ModelsFail::Unsupported),
            "{}",
            c.id
        );
    }
}

#[test]
fn every_http_connection_has_a_dialect() {
    for c in CONNS.iter().filter(|c| c.transport == Transport::Http) {
        assert!(dialect(c.id).is_some(), "{}", c.id);
    }
}
