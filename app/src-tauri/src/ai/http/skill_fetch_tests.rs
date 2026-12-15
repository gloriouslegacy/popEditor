use std::time::Instant;

use serde_json::json;

use super::*;
use crate::ai::http::fake_server::{FakeServer, Step};

const PARTS: [&str; 4] = ["acme", "skills.repo", "main", "brand/voice-1"];
const LONG: Duration = Duration::from_secs(60);
const TEXT: &str = "---\nname: brand-voice\n---\nbody\n";
const NOT_FOUND: ErrorCode = ErrorCode::SkillNotFound;
const DOWNLOAD: ErrorCode = ErrorCode::SkillDownload;

type Out = Result<Vec<u8>, AppError>;

/// params 가 비어 있는 실패(사용자 값을 싣지 않음, T14.5).
fn fail(code: ErrorCode) -> Out {
    Err(AppError::new(code, &[]))
}

/// 가짜 서버로 받고 받은 요청 원문도 돌려준다. 뒤에 성공 응답을 하나 더 두어 재시도가 있으면 드러난다.
fn call_with(step: Step, deadline: Duration) -> (Out, Vec<String>) {
    let server = FakeServer::start(vec![step, Step::status(200).body(file_json(TEXT))]);
    let out = fetch_at(&server.url(""), PARTS, deadline);
    (out, server.requests())
}

fn call(step: Step) -> Out {
    let (out, seen) = call_with(step, LONG);
    assert_eq!(seen.len(), 1, "exactly one request");
    out
}

fn ok_body(body: impl Into<Vec<u8>>) -> Out {
    call(Step::status(200).body(body))
}

/// GitHub 처럼 60자마다 줄바꿈을 넣은 base64.
fn file_json(text: &str) -> String {
    let b64 = STANDARD.encode(text);
    let lines: Vec<_> = b64
        .as_bytes()
        .chunks(60)
        .map(String::from_utf8_lossy)
        .collect();
    json!({ "type": "file", "encoding": "base64", "content": lines.join("\n") }).to_string()
}

#[test]
fn ok_decodes_and_sends_exact_path_without_auth() {
    let (out, seen) = call_with(Step::status(200).body(file_json(TEXT)), LONG);
    assert_eq!(out, Ok(TEXT.as_bytes().to_vec()));
    assert_eq!(seen.len(), 1);
    let head = seen[0]
        .split("\r\n\r\n")
        .next()
        .expect("head")
        .to_lowercase();
    let mut lines = head.lines();
    let want = "get /repos/acme/skills.repo/contents/brand/voice-1/skill.md?ref=main http/1.1";
    assert_eq!(lines.next(), Some(want));
    let mut names: Vec<_> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, _)| n)
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["accept", "host", "user-agent"], "{head}");
    assert!(
        head.contains("accept: application/vnd.github+json"),
        "{head}"
    );
    assert!(head.contains("user-agent: popeditor/"), "{head}");
}

#[test]
fn status_codes_map_without_retry() {
    let cases = [
        (404, NOT_FOUND),
        (301, NOT_FOUND),
        (302, NOT_FOUND),
        (307, NOT_FOUND),
        (403, DOWNLOAD),
        (429, DOWNLOAD),
        (500, DOWNLOAD),
        (503, DOWNLOAD),
        (201, DOWNLOAD),
        (401, DOWNLOAD),
    ];
    for (status, want) in cases {
        let step = Step::status(status).header("Location", "http://127.0.0.1:1/x");
        assert_eq!(call(step.body("{}")), fail(want), "{status}");
    }
}

#[test]
fn redirect_is_not_followed() {
    let server = FakeServer::start(vec![Step::status(200).body(file_json(TEXT))]);
    let target = server.url("/other");
    let (out, _) = call_with(Step::status(302).header("Location", &target), LONG);
    assert_eq!(out, fail(NOT_FOUND));
    assert!(server.requests().is_empty());
}

#[test]
fn network_failure_and_deadline_are_download_errors() {
    assert_eq!(call(Step::drop_conn()), fail(DOWNLOAD));
    let started = Instant::now();
    let slow = Step::status(200).delay(Duration::from_secs(5));
    let (out, seen) = call_with(slow, Duration::from_millis(300));
    assert_eq!(out, fail(DOWNLOAD));
    assert_eq!(seen.len(), 1);
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(limits::get().skill_download_deadline_secs, 30);
}

#[test]
fn response_and_decoded_size_limits() {
    let max = limits::get().skill_download_max_bytes;
    assert_eq!(max, 1 << 20);
    let head = "{\"type\":\"dir\",\"pad\":\"";
    let pad = |n: usize| format!("{head}{}\"}}", "x".repeat(n - head.len() - 2));
    assert_eq!(pad(max).len(), max);
    assert_eq!(ok_body(pad(max)), fail(NOT_FOUND));
    assert_eq!(ok_body(pad(max + 1)), fail(DOWNLOAD));

    let l = limits::get();
    let cap = l.skill_body_max_bytes + l.skill_frontmatter_max_bytes;
    let at_cap = "a".repeat(cap);
    assert_eq!(ok_body(file_json(&at_cap)), Ok(at_cap.clone().into_bytes()));
    let over = AppError::new(
        ErrorCode::FileSizeKib,
        &[("file", "SKILL.md"), ("limit", "128")],
    );
    assert_eq!(ok_body(file_json(&format!("{at_cap}a"))), Err(over));
}

#[test]
fn only_base64_file_objects_are_accepted() {
    let b64 = STANDARD.encode(TEXT);
    let not_found = [
        json!([{ "type": "file", "name": "SKILL.md" }]).to_string(),
        json!({ "type": "dir", "encoding": "base64", "content": b64 }).to_string(),
        json!({ "type": "file", "encoding": "none", "content": "" }).to_string(),
        json!({ "type": "file", "encoding": "base64" }).to_string(),
        json!({ "type": "symlink", "target": "x" }).to_string(),
        "not json".to_owned(),
    ];
    for body in not_found {
        assert_eq!(ok_body(body.clone()), fail(NOT_FOUND), "{body}");
    }
    let bad = json!({ "type": "file", "encoding": "base64", "content": "@@@=" });
    assert_eq!(ok_body(bad.to_string()), fail(DOWNLOAD));
}

#[test]
fn bad_segments_send_no_request() {
    let server = FakeServer::start(vec![Step::status(200).body(file_json(TEXT))]);
    let base = server.url("");
    let bad = [
        ["", "r", "main", "f"],
        ["o", "r/x", "main", "f"],
        ["o", "..", "main", "f"],
        ["o", "r", "feat/x", "f"],
        ["o", "r", "main", "a//b"],
        ["o", "r", "main", "a/../b"],
        ["o", "r", "main", "a/./b"],
        ["o", "r", "main", "/a"],
        ["o", "r", "main", "a/"],
        ["o", "r", "main", ""],
        ["o", "r", "main?x=1", "f"],
        ["o", "r", "main", "a%2e"],
        ["o@h", "r", "main", "f"],
        ["o", "r", "main", "f#x"],
        ["o", "r", "m ain", "f"],
        ["o", "r", "main", "스킬"],
    ];
    for parts in bad {
        assert_eq!(
            fetch_at(&base, parts, LONG),
            fail(ErrorCode::SkillLink),
            "{parts:?}"
        );
    }
    assert!(server.requests().is_empty());
    let want =
        "https://api.github.com/repos/acme/skills.repo/contents/brand/voice-1/SKILL.md?ref=main";
    assert_eq!(url_of(BASE, PARTS).expect("ok"), want);
}
