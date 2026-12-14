// ai http client: 요청 한 번(재시도 포함)의 허용 호스트·시간·본문 상한·취소·상태 분류(connect.md V-5).
// 호출자는 동기(spawn_blocking 안)이고, 호출마다 current-thread 런타임을 만든다.
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
use reqwest::{Method, Url};

use super::classify::{classify, request_id, HttpFail};
use super::sse::{Lines, Sink};
use crate::ai::conn::Conn;

/// 오류 응답은 분류·첫 줄에만 쓰므로 이만큼만 읽는다.
const ERROR_BODY_MAX: usize = 8 * 1024;
const RETRY_STATUS: [u16; 3] = [429, 503, 529];
const MAX_RETRY: usize = 2;
const RETRY_AFTER_CAP_SECS: u32 = 20;

/// 시간 값. 테스트는 짧은 값을 넣어 실제 대기 없이 같은 흐름을 돈다.
#[derive(Debug, Clone, Copy)]
pub(super) struct Timing {
    pub connect: Duration,
    /// n번째 재시도 앞 기본 대기(`Retry-After` 가 없을 때).
    pub backoff: [Duration; MAX_RETRY],
    /// `Retry-After` 1초의 길이.
    pub second: Duration,
    /// 취소 플래그·마감 확인 간격.
    pub tick: Duration,
}

impl Timing {
    pub(super) const PROD: Timing = Timing {
        connect: Duration::from_secs(10),
        backoff: [Duration::from_secs(2), Duration::from_secs(5)],
        second: Duration::from_secs(1),
        tick: Duration::from_millis(100),
    };
}

pub(super) struct Request<'a> {
    pub conn: &'static Conn,
    pub method: Method,
    /// 앱이 만든 주소만. 키·토큰을 쿼리에 넣지 않는다.
    pub url: &'a str,
    /// 키·토큰 헤더 값은 호출자가 먼저 redact 에 등록한다.
    pub headers: &'a [(&'static str, String)],
    pub body: Option<&'a [u8]>,
    /// 성공 응답 본문 상한(바이트). 넘으면 TooLarge.
    pub limit: usize,
    /// 재시도 대기를 포함한 전체 마감.
    pub deadline: Duration,
    pub cancel: &'a AtomicBool,
    pub timing: Timing,
}

#[derive(Debug)]
pub(super) struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

/// 성공 본문을 모아 돌려준다.
pub(super) fn fetch(req: &Request) -> Result<Reply, HttpFail> {
    let mut body = Vec::new();
    let status = execute(req, &mut |chunk| {
        body.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(Reply { status, body })
}

/// 성공 본문을 `\n` 줄 단위(끝 `\r` 제거, 64KiB 넘는 줄은 TooLarge)로 넘긴다.
/// 줄바꿈 없이 끝난 마지막 줄도 넘긴다. `on_line` 이 Err 를 내면 읽기를 멈추고 그 값을 돌려준다.
pub(super) fn stream_lines(req: &Request, on_line: Sink) -> Result<u16, HttpFail> {
    let mut lines = Lines::default();
    let status = execute(req, &mut |chunk| lines.push(chunk, on_line))?;
    lines.finish(on_line)?;
    Ok(status)
}

/// `once` 의 응답. 성공이 아니면 본문은 읽지 않아 비어 있다.
#[derive(Default)]
pub(super) struct Once {
    pub status: u16,
    pub retry_after: Option<HeaderValue>,
    pub body: Vec<u8>,
}

/// 재시도·상태 분류 없이 한 번. 연결의 허용 호스트 대신 `only` 와 똑같은 주소만 보낸다(다르면 Blocked).
pub(super) fn once(req: &Request, only: &str) -> Result<Once, HttpFail> {
    let url = Url::parse(req.url).map_err(|_| HttpFail::Blocked)?;
    if req.url != only && !is_fake_server(&url) {
        return Err(HttpFail::Blocked);
    }
    let (rt, client) = prepare(&req.timing)?;
    let started = Instant::now();
    let end = started + req.deadline;
    let mut out = Once::default();
    let result = rt.block_on(async {
        let resp = send_once(req, &client, &url, end).await?;
        out.status = resp.status().as_u16();
        out.retry_after = resp.headers().get(RETRY_AFTER).cloned();
        if resp.status().is_success() {
            let sink: Sink = &mut |c| {
                out.body.extend_from_slice(c);
                Ok(())
            };
            let read = read_body(req, end, resp, req.limit, sink).await;
            read.map_err(|(_, fail)| fail)?;
        }
        Ok(())
    });
    let status = (out.status != 0).then_some(out.status);
    let ok = result.is_ok() && (200..300).contains(&out.status);
    log_attempt(req.conn, status, started, 0, out.body.len(), "-", ok);
    result.map(|()| out)
}

fn execute(req: &Request, sink: Sink) -> Result<u16, HttpFail> {
    let url = allowed_url(req.conn, req.url)?;
    let (rt, client) = prepare(&req.timing)?;
    let end = Instant::now() + req.deadline;
    rt.block_on(attempts(req, &client, &url, end, sink))
}

fn prepare(timing: &Timing) -> Result<(tokio::runtime::Runtime, reqwest::Client), HttpFail> {
    install_crypto();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| HttpFail::Network {
            cause: format!("runtime build failed: {e}"),
        })?;
    let client = reqwest::Client::builder()
        .connect_timeout(timing.connect)
        // 다른 호스트로 넘어가면 허용 목록을 벗어난다.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(network)?;
    Ok((rt, client))
}

fn is_fake_server(url: &Url) -> bool {
    cfg!(test) && url.scheme() == "http" && url.host_str() == Some("127.0.0.1")
}

/// 운영 빌드는 https + 연결 표의 호스트 + 기본 포트만. 테스트 빌드만 가짜 서버(http://127.0.0.1:<포트>) 허용.
fn allowed_url(conn: &Conn, raw: &str) -> Result<Url, HttpFail> {
    let url = Url::parse(raw).map_err(|_| HttpFail::Blocked)?;
    let host = url.host_str().unwrap_or("");
    // `port()` 는 스킴 기본 포트(443)를 적으면 None 이다.
    let listed = url.scheme() == "https" && conn.hosts.contains(&host) && url.port().is_none();
    if (listed || is_fake_server(&url)) && url.username().is_empty() && url.password().is_none() {
        Ok(url)
    } else {
        Err(HttpFail::Blocked)
    }
}

/// reqwest(rustls-no-provider)는 프로세스 기본 암호 구현이 있어야 클라이언트를 만든다(이미 있으면 넘어감).
/// `ClientConfig::builder()` 는 rustls 기능(ring 만 켬)으로 기본 구현을 골라 설치하고, 경합에 지면 남이 설치한 것을 쓴다.
/// `ring::default_provider()` 를 직접 부르지 않는 것은 0.23.48 에서 deprecated(양자 내성 없음)라서다 — 설치되는 구현은 같다.
fn install_crypto() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::ClientConfig::builder();
    }
}

async fn attempts(
    req: &Request<'_>,
    client: &reqwest::Client,
    url: &Url,
    end: Instant,
    sink: Sink<'_>,
) -> Result<u16, HttpFail> {
    let mut retry = 0;
    loop {
        let started = Instant::now();
        let resp = match send_once(req, client, url, end).await {
            Ok(resp) => resp,
            Err(fail) => {
                log_attempt(req.conn, None, started, retry, 0, "-", false);
                return Err(fail);
            }
        };
        let status = resp.status().as_u16();
        let rid = request_id(resp.headers());
        if RETRY_STATUS.contains(&status) && retry < MAX_RETRY {
            log_attempt(req.conn, Some(status), started, retry, 0, &rid, false);
            let wait = retry_wait(&req.timing, retry, resp.headers());
            log::warn!(target: "ai", "http retry wait conn={} status={status} wait_ms={} retry={}", req.conn.id, wait.as_millis(), retry + 1);
            drop(resp);
            guard(req, end, tokio::time::sleep(wait)).await?;
            retry += 1;
            continue;
        }
        let (bytes, result) = finish(req, end, resp, sink).await;
        log_attempt(
            req.conn,
            Some(status),
            started,
            retry,
            bytes,
            &rid,
            result.is_ok(),
        );
        return result;
    }
}

async fn send_once(
    req: &Request<'_>,
    client: &reqwest::Client,
    url: &Url,
    end: Instant,
) -> Result<reqwest::Response, HttpFail> {
    let mut builder = client.request(req.method.clone(), url.clone());
    // 키 헤더가 Debug 출력·HTTP/2 헤더 압축 표에 남지 않게 값은 모두 민감으로 둔다.
    for (name, value) in req.headers {
        let mut value = HeaderValue::from_str(value).map_err(|_| HttpFail::Network {
            cause: format!("invalid header value name={name}"),
        })?;
        value.set_sensitive(true);
        builder = builder.header(*name, value);
    }
    if let Some(body) = req.body {
        builder = builder.body(body.to_vec());
    }
    guard(req, end, builder.send()).await?.map_err(network)
}

/// 성공이면 상한까지 sink 로, 아니면 오류 본문 8KiB 까지 읽고 분류한다. 읽은 바이트 수도 돌려준다.
async fn finish(
    req: &Request<'_>,
    end: Instant,
    resp: reqwest::Response,
    sink: Sink<'_>,
) -> (usize, Result<u16, HttpFail>) {
    let status = resp.status().as_u16();
    if resp.status().is_success() {
        return match read_body(req, end, resp, req.limit, sink).await {
            Ok(n) => (n, Ok(status)),
            Err((n, fail)) => (n, Err(fail)),
        };
    }
    let mut body = Vec::new();
    match read_body(req, end, resp, ERROR_BODY_MAX, &mut |c| {
        body.extend_from_slice(c);
        Ok(())
    })
    .await
    {
        Err((n, fail @ (HttpFail::Cancelled | HttpFail::Timeout))) => (n, Err(fail)),
        // 오류 본문은 상한에서 자르거나 끊겨도 받은 만큼으로 분류한다.
        Ok(n) | Err((n, _)) => (n, Err(classify(status, &body))),
    }
}

/// 상한을 넘는 조각은 상한까지만 넘기고 TooLarge. sink 의 Err 는 그대로 돌려준다.
async fn read_body(
    req: &Request<'_>,
    end: Instant,
    mut resp: reqwest::Response,
    cap: usize,
    sink: Sink<'_>,
) -> Result<usize, (usize, HttpFail)> {
    let mut total = 0;
    loop {
        let chunk = match guard(req, end, resp.chunk()).await {
            Ok(Ok(Some(chunk))) => chunk,
            Ok(Ok(None)) => return Ok(total),
            Ok(Err(e)) => return Err((total, network(e))),
            Err(fail) => return Err((total, fail)),
        };
        let take = chunk.len().min(cap - total);
        total += take;
        sink(&chunk[..take]).map_err(|fail| (total, fail))?;
        if take < chunk.len() {
            return Err((total, HttpFail::TooLarge));
        }
    }
}

/// `fut` 를 기다리며 `tick` 마다 취소 플래그와 마감을 본다(tokio macros 없이, 메인 결정 2026-12-10).
async fn guard<F: Future>(req: &Request<'_>, end: Instant, fut: F) -> Result<F::Output, HttpFail> {
    let mut fut = std::pin::pin!(fut);
    loop {
        if req.cancel.load(Ordering::Relaxed) {
            return Err(HttpFail::Cancelled);
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(HttpFail::Timeout);
        }
        let wait = left.min(req.timing.tick);
        if let Ok(out) = tokio::time::timeout(wait, fut.as_mut()).await {
            return Ok(out);
        }
    }
}

/// `Retry-After`(초) 는 min(값, 20), 없거나 날짜 꼴이면 기본 대기.
fn retry_wait(t: &Timing, retry: usize, headers: &HeaderMap) -> Duration {
    headers
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u32>().ok())
        .map_or(t.backoff[retry], |secs| {
            t.second * secs.min(RETRY_AFTER_CAP_SECS)
        })
}

/// 원인 사슬을 한 줄로(URL 은 뺀다).
fn network(e: reqwest::Error) -> HttpFail {
    let e = e.without_url();
    let mut cause = e.to_string();
    let mut source = std::error::Error::source(&e);
    while let Some(s) = source {
        cause.push_str(": ");
        cause.push_str(&s.to_string());
        source = s.source();
    }
    HttpFail::Network { cause }
}

/// 시도마다 측정 한 줄. 실패는 jobs 가 종단 한 줄을 남기므로 DEBUG(D6-1).
fn log_attempt(
    conn: &Conn,
    status: Option<u16>,
    started: Instant,
    retry: usize,
    bytes: usize,
    rid: &str,
    ok: bool,
) {
    let level = if ok {
        log::Level::Info
    } else {
        log::Level::Debug
    };
    let status = status.map_or_else(|| "-".to_owned(), |s| s.to_string());
    let ms = started.elapsed().as_millis();
    log::log!(target: "ai", level, "http conn={} status={status} ms={ms} retry={retry} bytes={bytes} req={rid}", conn.id);
}

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;
