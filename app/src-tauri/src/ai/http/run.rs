// ai http run: HTTP 연결 생성 한 번(connect.md V-5) — 방언 본문 → client 스트림 → SSE → 방언이 모은 글(payload).
use reqwest::Method;

use super::anthropic::{self, Collect};
use super::classify::HttpFail;
use super::client::{self, Request, Timing};
use super::sse::Parser;
use crate::ai::conn::{Conn, Group};
use crate::ai::model;
use crate::ai::run::{Cause, Fail, RunInput, MAX_OUTPUT};
use crate::ai::RunErrorKind as K;
use crate::error::AppError;

/// 원시 스트림 상한(SSE 덧붙임 포함, 메인 결정 2026-12-10 M2). 모은 글 상한은 `MAX_OUTPUT`(1MiB).
const RAW_MAX: usize = 16 * 1024 * 1024;

/// 주소·시간 값. 운영은 `PROD`, 테스트는 가짜 서버 주소와 짧은 시간.
pub(in crate::ai) struct Route<'a> {
    /// None 이면 연결 방언의 주소.
    pub(super) url: Option<&'a str>,
    pub(super) timing: Timing,
}

impl Route<'static> {
    pub(in crate::ai) const PROD: Self = Self {
        url: None,
        timing: Timing::PROD,
    };
}

/// 방언이 붙은 HTTP 연결인가(실행 가능 판정의 단일 원천, `ai::run::runnable` 도 이것을 본다).
pub(in crate::ai) fn supported(id: &str) -> bool {
    id == "anthropic"
}

/// 성공이면 모은 글. 방언이 없으면 키를 읽지 않고 NoProvider. 키 원문은 헤더로만 가고 why 에 넣지 않는다.
pub(in crate::ai) fn run(
    conn: &'static Conn,
    input: &RunInput,
    load_key: fn(&str) -> Result<Option<String>, AppError>,
    route: &Route,
) -> Result<String, Fail> {
    if !supported(conn.id) {
        let why = format!("http dialect missing conn={}", conn.id);
        return Err((Cause::NoProvider, Some(why)));
    }
    let key = match load_key(conn.id) {
        Ok(Some(key)) => key,
        Ok(None) => return Err((Cause::KeyRead, Some("key missing".to_owned()))),
        Err(e) => return Err((Cause::KeyRead, Some(e.for_log().to_string()))),
    };
    // shortcut: 첨부 이미지는 아직 본문에 넣지 않는다(P13 이미지 본문에서 넣는다).
    if !input.attachments.is_empty() {
        let n = input.attachments.len();
        log::debug!(target: "ai", "http attachments dropped conn={} count={n}", conn.id);
    }
    // shortcut: 기본 모델(None)은 고정 목록 첫 모델, 연결별 기본 모델이 정해지면 다시 본다.
    let fixed = || model::catalog(conn.id).models[0];
    let model = input.choice.model.unwrap_or_else(fixed);
    let body = anthropic::body(model, &input.stdin);
    let headers = anthropic::headers(key);
    let req = Request {
        conn,
        method: Method::POST,
        url: route.url.unwrap_or(anthropic::URL),
        headers: &headers,
        body: Some(&body),
        limit: RAW_MAX,
        deadline: input.deadline,
        cancel: &input.cancel,
        timing: route.timing,
    };
    let mut parser = Parser::default();
    let mut collect = Collect::new(MAX_OUTPUT);
    client::stream_lines(&req, &mut |line| match parser.line(line)? {
        Some(ev) => collect.event(&ev),
        None => Ok(()),
    })
    .map_err(|fail| cause(fail, conn))?;
    let end = parser.finish();
    collect.finish().map_err(|why| {
        let why = format!("{why} end={end:?}");
        (Cause::Cli(K::BadEnvelope), Some(why))
    })
}

/// HTTP 실패 → 실행 실패 원인(connect.md V-5 상태 → 코드 표). 원인 사슬은 why 로(로그에만).
fn cause(fail: HttpFail, conn: &Conn) -> Fail {
    match fail {
        HttpFail::Auth if conn.group == Group::Key => (Cause::Cli(K::Key), None),
        HttpFail::Auth => (Cause::Cli(K::Login), None),
        HttpFail::Limit => (Cause::Cli(K::Limit), None),
        HttpFail::Busy => (Cause::Busy, None),
        HttpFail::Network { cause } => (Cause::Network, Some(cause)),
        HttpFail::Blocked => (Cause::Network, Some("host not allowed".to_owned())),
        HttpFail::Other { detail } => {
            let detail = Some(detail);
            (Cause::Cli(K::Cli { detail }), None)
        }
        HttpFail::Timeout => (Cause::Timeout, None),
        HttpFail::Cancelled => (Cause::Cancelled, None),
        HttpFail::TooLarge => {
            let why = "response over limit".to_owned();
            (Cause::Cli(K::BadEnvelope), Some(why))
        }
    }
}
