// ai http run: HTTP 연결 생성 한 번(connect.md V-5) — 방언 본문 → client 스트림 → SSE → 방언이 모은 글(payload).
use std::collections::BTreeMap;

use popeditor_render::FitError;
use reqwest::Method;
use serde_json::Value;

use super::classify::HttpFail;
use super::client::{self, Request, Timing};
use super::image::{self, ImageError, Shape};
use super::sse::{Parser, SseEvent};
use super::{anthropic, gemini, openai, openrouter};
use crate::ai::conn::{Conn, Group};
use crate::ai::model::{self, Effort};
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

#[derive(Clone, Copy)]
pub(super) enum Dialect {
    Anthropic,
    OpenAi,
    Gemini,
    OpenRouter,
}

/// 연결 → 방언 표. 방언 판정은 이 표 한 곳이다(모델 목록 조회도 이것을 본다).
pub(super) fn dialect(id: &str) -> Option<Dialect> {
    match id {
        "anthropic" => Some(Dialect::Anthropic),
        "openai" => Some(Dialect::OpenAi),
        "google" => Some(Dialect::Gemini),
        "openrouter" => Some(Dialect::OpenRouter),
        _ => None,
    }
}

/// 방언이 붙은 HTTP 연결인가(실행 가능 판정의 단일 원천, `ai::run::runnable` 도 이것을 본다).
pub(in crate::ai) fn supported(id: &str) -> bool {
    dialect(id).is_some()
}

/// 성공이면 모은 글. 방언이 없으면 키를 읽지 않고 NoProvider. 키 원문은 헤더로만 가고 why 에 넣지 않는다.
pub(in crate::ai) fn run(
    conn: &'static Conn,
    input: &RunInput,
    load_key: fn(&str) -> Result<Option<String>, AppError>,
    route: &Route,
) -> Result<String, Fail> {
    let Some(dialect) = dialect(conn.id) else {
        let why = format!("http dialect missing conn={}", conn.id);
        return Err((Cause::NoProvider, Some(why)));
    };
    let key = match load_key(conn.id) {
        Ok(Some(key)) => key,
        Ok(None) => return Err((Cause::KeyRead, Some("key missing".to_owned()))),
        Err(e) => return Err((Cause::KeyRead, Some(e.for_log().to_string()))),
    };
    // shortcut: 기본 모델(None)은 고정 목록 첫 모델, 연결별 기본 모델이 정해지면 다시 본다.
    let fixed = || model::catalog(conn.id).models[0];
    let model = input.choice.model.unwrap_or_else(fixed);
    let effort = effort(conn.id, model, input.choice.effort);
    let prompt = &input.stdin;
    match dialect {
        Dialect::Anthropic => {
            let text = anthropic::body(model, effort, prompt, Vec::new());
            let parts = images(input, Shape::Anthropic, &text)?;
            let body = anthropic::body(model, effort, prompt, parts);
            let headers = anthropic::headers(key);
            let req = request(conn, input, route, anthropic::URL, &headers, &body);
            use anthropic::Collect as C;
            collect(&req, C::new(MAX_OUTPUT), C::event, C::finish)
        }
        Dialect::OpenAi => {
            let text = openai::body(model, effort, prompt, Vec::new());
            let parts = images(input, Shape::OpenAi, &text)?;
            let body = openai::body(model, effort, prompt, parts);
            let headers = openai::headers(key);
            let req = request(conn, input, route, openai::URL, &headers, &body);
            use openai::Collect as C;
            collect(&req, C::new(MAX_OUTPUT), C::event, C::finish)
        }
        Dialect::Gemini => {
            let text = gemini::body(effort, prompt, Vec::new());
            let (headers, body) = (
                gemini::headers(key),
                gemini::body(effort, prompt, images(input, Shape::Gemini, &text)?),
            );
            let Some(url) = gemini::url(model) else {
                let why = format!("gemini model id rejected model={model:?}");
                return Err((Cause::Cli(K::BadEnvelope), Some(why)));
            };
            let req = request(conn, input, route, &url, &headers, &body);
            use gemini::Collect as C;
            collect(&req, C::new(MAX_OUTPUT), C::event, C::finish)
        }
        Dialect::OpenRouter => {
            // 첨부는 보내지 않는다: 무료 연결은 jobs 가 글 설명으로 대체한다(spec F12).
            let headers = openrouter::headers(key);
            let body = openrouter::body(model, effort, prompt);
            let req = request(conn, input, route, openrouter::URL, &headers, &body);
            use openrouter::Collect as C;
            collect(&req, C::new(MAX_OUTPUT), C::event, C::finish)
        }
    }
}

/// 요청에 실을 강도(spec F18): 그 모델 강도 목록 안으로 `model::lowered` 한 값, 목록이 비면(강도 없는 모델) None.
/// HTTP 연결은 등록부에 강도가 없어 빈 표를 넘긴다.
pub(super) fn effort(conn: &str, model: &str, chosen: Option<Effort>) -> Option<Effort> {
    let levels = model::model_efforts(conn, Some(model), &BTreeMap::new());
    chosen
        .filter(|_| !levels.is_empty())
        .map(|e| model::lowered(&levels, e))
}

/// 첨부 이미지 조각. `ImageExt::inline` 이 아닌 것(SVG)은 본문에 싣지 않는다(글 설명으로 대체, connect.md V-8). `text` 는 이미지 없이 만든 본문.
fn images(input: &RunInput, shape: Shape, text: &[u8]) -> Result<Vec<Value>, Fail> {
    let raster = input.attachments.iter().filter(|a| a.ext.inline());
    image::parts(shape, raster, text.len()).map_err(image_fail)
}

/// 이미지 실패 → 첨부 원인(spec F12: 크기 초과 E_FILE_SIZE, 픽셀 초과 E_IMAGE_PIXELS, 그 밖 E_FILE_BROKEN).
/// 파일 이름은 why 에 넣지 않는다.
fn image_fail(e: ImageError) -> Fail {
    let (cause, why) = match e {
        ImageError::TooLarge {
            file_name: file,
            limit_mb,
        } => {
            let why = format!("image over limit limit_mb={limit_mb}");
            (Cause::FileSize { file, limit_mb }, why)
        }
        ImageError::Fit {
            file_name: file,
            source: source @ FitError::TooManyPixels { max_pixels, .. },
        } => (
            Cause::ImagePixels { file, max_pixels },
            format!("image fit {source}"),
        ),
        ImageError::Fit {
            file_name: file,
            source,
        } => (Cause::FileBroken { file }, format!("image fit {source}")),
        ImageError::Read {
            file_name: file,
            source,
        } => {
            let (os, kind) = (source.raw_os_error(), source.kind());
            let why = format!("image read os_code={os:?} error_kind={kind:?}");
            (Cause::FileBroken { file }, why)
        }
        ImageError::Unsupported { file_name: file } => (
            Cause::FileBroken { file },
            "image format unsupported".to_owned(),
        ),
    };
    (cause, Some(why))
}

/// `own` 은 방언 주소, 테스트 경로면 `route.url` 이 앞선다.
fn request<'a>(
    conn: &'static Conn,
    input: &'a RunInput,
    route: &Route<'a>,
    own: &'a str,
    headers: &'a [(&'static str, String)],
    body: &'a [u8],
) -> Request<'a> {
    Request {
        conn,
        method: Method::POST,
        url: route.url.unwrap_or(own),
        headers,
        body: Some(body),
        limit: RAW_MAX,
        deadline: input.deadline,
        cancel: &input.cancel,
        timing: route.timing,
    }
}

/// 성공 스트림을 SSE 이벤트로 나눠 방언 수집기 `c` 에 넘긴다. 수집기가 끝 이벤트를 못 받았거나
/// 깨진 조각을 봤으면 BadEnvelope(→ E_BAD_RESPONSE), 사유에 스트림이 끝난 모양을 붙인다.
fn collect<C>(
    req: &Request,
    mut c: C,
    on_event: fn(&mut C, &SseEvent) -> Result<(), HttpFail>,
    done: fn(C) -> Result<String, &'static str>,
) -> Result<String, Fail> {
    let mut parser = Parser::default();
    client::stream_lines(req, &mut |line| match parser.line(line)? {
        Some(ev) => on_event(&mut c, &ev),
        None => Ok(()),
    })
    .map_err(|fail| cause(fail, req.conn))?;
    let end = parser.finish();
    done(c).map_err(|why| {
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
