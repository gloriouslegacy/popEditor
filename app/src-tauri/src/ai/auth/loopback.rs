// ai auth loopback: OAuth 콜백을 받는 루프백 수신기(design/connect.md V-6, spec F12). HTTP 서버 크레이트 없이 요청 줄만 읽는다.
use super::pkce::{state_matches, Secret};
use crate::error::{text_in, Lang};
use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, ScopedJoinHandle};
use std::time::{Duration, Instant};

const MAX_HEAD: usize = 8 * 1024;
const POLL: Duration = Duration::from_millis(200);
/// 연결 하나의 읽기 전체·쓰기 상한. 말없는 연결이 줄줄이 와도 실제 콜백이 늦지 않게 짧게 둔다(V-6).
const CONN_IO: Duration = Duration::from_millis(300);
/// 동시에 처리하는 연결 수 상한. 넘는 연결은 받자마자 닫는다(말없는 연결 폭주로 스레드가 쌓이지 않게).
const MAX_CONNS: usize = 16;
/// `[::1]` 이 v4 가 고른 포트를 이미 쓰고 있을 때 두 주소를 새 임의 포트로 다시 묶는 횟수.
const V6_RETRIES: usize = 3;
const NOT_FOUND: &[u8] = b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n";
const PATH: &str = "/callback";

/// 성공이 아닌 끝. 문구 번역은 호출자: Bind → E_LOGIN `로그인 창을 열지 못했습니다`, Denied·Expired·Cancelled → 조용히 `로그인 필요`, Refused·NoCode·Io → E_LOGIN.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fail {
    Bind,
    Denied,
    Refused,
    NoCode,
    Io,
    Expired,
    Cancelled,
}

/// 콜백의 인가 code. Debug 는 값을 찍지 않는다. 로그·오류 params 에 넣지 않는다.
pub(crate) struct Code(String);

impl Code {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Code(..)")
    }
}

/// 묶인 수신기. `wait` 가 끝나면(어떤 결과든) 닫힌다.
pub(crate) struct Loopback {
    v4: TcpListener,
    v6: Option<TcpListener>,
    port: u16,
    redirect: String,
}

/// 127.0.0.1 의 OS 가 고른 포트에 묶고 같은 포트로 `[::1]` 도 묶어 본다. redirect 는 `http://localhost:<포트>/callback`.
pub(crate) fn bind() -> Result<Loopback, Fail> {
    open(0)
}

fn open(wanted: u16) -> Result<Loopback, Fail> {
    let mut retries = 0;
    loop {
        let (v4, port) = listen((Ipv4Addr::LOCALHOST, wanted).into()).map_err(|e| {
            log::warn!(target: "ai", "loopback bind failed error_kind={:?}", e.kind());
            Fail::Bind
        })?;
        let v6 = match listen((Ipv6Addr::LOCALHOST, port).into()) {
            Ok((l, _)) => Some(l),
            Err(e) if e.kind() == ErrorKind::AddrInUse && wanted == 0 && retries < V6_RETRIES => {
                retries += 1;
                continue;
            }
            Err(e) => {
                log::warn!(target: "ai", "loopback v6 bind failed port={port} retries={retries} error_kind={:?}", e.kind());
                None
            }
        };
        log::debug!(target: "ai", "loopback listening port={port} v6={} retries={retries}", v6.is_some());
        return Ok(Loopback {
            v4,
            v6,
            port,
            redirect: format!("http://localhost:{port}{PATH}"),
        });
    }
}

fn listen(addr: SocketAddr) -> io::Result<(TcpListener, u16)> {
    let listener = TcpListener::bind(addr)?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    Ok((listener, port))
}

impl Loopback {
    pub(crate) fn redirect_url(&self) -> &str {
        &self.redirect
    }

    /// state 가 맞는 지정 경로 GET 하나를 처리한다. 다른 요청(state 없음·틀림·깨진 쿼리 포함)은 404 후 계속 대기, `deadline`·`cancel` 은 200ms 마다 본다.
    pub(crate) fn wait(
        self,
        state: &Secret,
        deadline: Instant,
        cancel: &AtomicBool,
    ) -> Result<Code, Fail> {
        let started = Instant::now();
        let result = self.serve_until(state, deadline, cancel);
        let ms = started.elapsed().as_millis();
        log::debug!(target: "ai", "loopback finished port={} result={result:?} ms={ms}", self.port);
        result
    }

    fn serve_until(
        &self,
        state: &Secret,
        deadline: Instant,
        cancel: &AtomicBool,
    ) -> Result<Code, Fail> {
        let (tx, rx) = mpsc::channel();
        thread::scope(|s| {
            let mut workers = Vec::new();
            let result = 'serve: loop {
                if cancel.load(Ordering::SeqCst) {
                    break Err(Fail::Cancelled);
                }
                if Instant::now() >= deadline {
                    break Err(Fail::Expired);
                }
                if let Err(fail) = reap(&mut workers, false) {
                    break Err(fail);
                }
                let mut idle = true;
                for listener in std::iter::once(&self.v4).chain(self.v6.as_ref()) {
                    let stream = match self.accept(listener) {
                        Ok(Some(stream)) => stream,
                        Ok(None) => continue,
                        Err(fail) => break 'serve Err(fail),
                    };
                    idle = false;
                    // 상한이 차 있으면 stream 은 여기서 닫힌다.
                    if workers.len() < MAX_CONNS {
                        let tx = tx.clone();
                        workers.push(s.spawn(move || {
                            if let Some(result) = serve(stream, state) {
                                let _ = tx.send(result);
                            }
                        }));
                    }
                }
                let got = if idle {
                    rx.recv_timeout(POLL).ok()
                } else {
                    rx.try_recv().ok()
                };
                if let Some(result) = got {
                    break result;
                }
            };
            reap(&mut workers, true).and(result)
        })
    }

    /// 기다리는 연결 하나, 없으면 None.
    fn accept(&self, listener: &TcpListener) -> Result<Option<TcpStream>, Fail> {
        match listener.accept() {
            Ok((stream, _)) => Ok(Some(stream)),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::ConnectionAborted | ErrorKind::Interrupted
                ) =>
            {
                Ok(None)
            }
            Err(e) => {
                log::warn!(target: "ai", "loopback accept failed port={} error_kind={:?}", self.port, e.kind());
                Err(Fail::Io)
            }
        }
    }
}

/// 끝난 작업 스레드를 거둔다(`all` 이면 모두 기다림, 읽기·쓰기 각 `CONN_IO` 안에 끝남). 패닉은 오류로 본다.
fn reap(workers: &mut Vec<ScopedJoinHandle<'_, ()>>, all: bool) -> Result<(), Fail> {
    let (done, running): (Vec<_>, Vec<_>) = std::mem::take(workers)
        .into_iter()
        .partition(|w| all || w.is_finished());
    *workers = running;
    let panicked = done
        .into_iter()
        .map(ScopedJoinHandle::join)
        .filter(Result::is_err)
        .count();
    if panicked == 0 {
        return Ok(());
    }
    log::error!(target: "ai", "loopback worker panicked count={panicked}");
    Err(Fail::Io)
}

/// 연결 하나. state 가 맞는 콜백이면 결과, 아니면(404·크기 초과·시간 초과·끊김) None 으로 계속 대기.
fn serve(mut stream: TcpStream, state: &Secret) -> Option<Result<Code, Fail>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_write_timeout(Some(CONN_IO)).ok()?;
    let head = read_head(&mut stream)?;
    let line = head.split(|&b| b == b'\r').next().unwrap_or_default();
    let query = callback_query(line);
    let Some(result) = query.and_then(|q| check(q, state)) else {
        log::debug!(target: "ai", "loopback request ignored callback_path={}", query.is_some());
        let _ = stream.write_all(NOT_FOUND);
        return None;
    };
    let body = page();
    let page = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nContent-Security-Policy: default-src 'none'\r\n\
         Referrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if let Err(e) = stream.write_all(page.as_bytes()) {
        log::warn!(target: "ai", "loopback page write failed error_kind={:?}", e.kind());
    }
    Some(result)
}

/// 완료 페이지. 앱 화면 언어를 모르는 브라우저라 두 언어 문단을 한 장에 함께 쓴다(F14).
fn page() -> String {
    let para = |lang: Lang, tag: &str| {
        let text = escape(text_in(lang, "L_AUTH_DONE_PAGE"));
        format!("<p lang=\"{tag}\">{text}</p>")
    };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>popEditor</title></head><body>{}{}</body></html>",
        para(Lang::Ko, "ko"),
        para(Lang::En, "en")
    )
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// 요청 줄·헤더를 빈 줄까지 읽는다. `MAX_HEAD` 를 넘거나 `CONN_IO` 안에 못 끝나면 None.
fn read_head(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let end = Instant::now() + CONN_IO;
    let mut head = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let room = (MAX_HEAD - head.len()).min(chunk.len());
        if left.is_zero() || room == 0 {
            return None;
        }
        stream.set_read_timeout(Some(left)).ok()?;
        let n = stream.read(&mut chunk[..room]).ok().filter(|&n| n > 0)?;
        head.extend_from_slice(&chunk[..n]);
        if head.windows(4).any(|w| w == b"\r\n\r\n") {
            return Some(head);
        }
    }
}

/// `GET /callback?<query> HTTP/1.x` 이면 query.
fn callback_query(line: &[u8]) -> Option<&str> {
    let mut parts = std::str::from_utf8(line).ok()?.split(' ');
    let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
    if method != "GET" || !version.starts_with("HTTP/1.") || parts.next().is_some() {
        return None;
    }
    let (p, query) = target.split_once('?').unwrap_or((target, ""));
    (p == PATH).then_some(query)
}

/// state 가 맞는 콜백만 결과(error 종류 또는 code). state 없음·틀림·같은 이름 두 번·디코딩 실패는 위조로 보고 None.
fn check(query: &str, state: &Secret) -> Option<Result<Code, Fail>> {
    let (mut error, mut got_state, mut code) = (None, None, None);
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let slot = match decode(k)?.as_str() {
            "error" => &mut error,
            "state" => &mut got_state,
            "code" => &mut code,
            _ => continue,
        };
        if slot.replace(decode(v)?).is_some() {
            return None;
        }
    }
    if !state_matches(state, &got_state?) {
        return None;
    }
    Some(match error.as_deref() {
        Some("access_denied") => Err(Fail::Denied),
        Some(_) => Err(Fail::Refused),
        None => code.filter(|c| !c.is_empty()).map(Code).ok_or(Fail::NoCode),
    })
}

/// 퍼센트 디코딩(`+` 는 공백). 깨진 `%XX`·UTF-8 이 아니면 None.
fn decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = s
                    .get(i + 1..i + 3)
                    .filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
#[path = "loopback_tests.rs"]
mod tests;
