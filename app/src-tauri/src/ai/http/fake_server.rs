// ai http fake_server: 테스트 전용 가짜 HTTP 서버(127.0.0.1 임의 포트). 연결 하나 = 시나리오 한 칸, 응답 뒤 연결을 닫는다.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::json;

use super::client::Timing;
use super::run::Route;
use crate::ai::run::{run_with, Http, RunError, RunInput};
use crate::error::AppError;

/// 재시도·연결 대기를 ms 로 줄인 시간 값(방언 테스트의 FAST 와 같은 값).
const FAST: Timing = Timing {
    connect: Duration::from_secs(1),
    backoff: [Duration::from_millis(1), Duration::from_millis(2)],
    second: Duration::from_millis(1),
    tick: Duration::from_millis(10),
};

/// `run::run` 과 같은 실행이되 HTTP 연결은 가짜 서버 `url`·짧은 대기·키 대역 `key` 로 보낸다(다른 모듈 종단 테스트용).
pub(crate) fn run_at(
    url: &str,
    input: &RunInput,
    key: fn(&str) -> Result<Option<String>, AppError>,
) -> Result<String, RunError> {
    let route = Route {
        url: Some(url),
        timing: FAST,
    };
    run_with(input, &|_| None, &Http { key, route })
}

/// 응답 한 번의 모양.
#[derive(Clone, Default)]
pub(crate) struct Step {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    delay: Duration,
    chunk: Option<(usize, Duration)>,
    drop_conn: bool,
}

impl Step {
    pub(crate) fn status(status: u16) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }

    pub(crate) fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    pub(crate) fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// 응답 머리를 보내기 전 지연.
    pub(crate) fn delay(mut self, d: Duration) -> Self {
        self.delay = d;
        self
    }

    /// 본문을 `size` 바이트씩 `gap` 간격으로 끊어 보낸다.
    pub(crate) fn chunks(mut self, size: usize, gap: Duration) -> Self {
        self.chunk = Some((size, gap));
        self
    }

    /// 요청을 읽고 응답 없이 연결을 끊는다.
    pub(crate) fn drop_conn() -> Self {
        Self {
            drop_conn: true,
            ..Self::default()
        }
    }

    /// HTTP 연결 `conn` 방언의 성공 스트림(200 SSE): 글 `text` 한 조각 + 끝 이벤트.
    pub(crate) fn stream(conn: &str, text: &str) -> Self {
        let body = match conn {
            "anthropic" => {
                let delta = json!({"type": "text_delta", "text": text});
                let delta = json!({"type": "content_block_delta", "index": 0, "delta": delta});
                let stop = json!({"type": "message_stop"});
                format!("event: content_block_delta\ndata: {delta}\n\nevent: message_stop\ndata: {stop}\n\n")
            }
            "openai" => {
                let delta = json!({"type": "response.output_text.delta", "delta": text});
                let done =
                    json!({"type": "response.completed", "response": {"status": "completed"}});
                format!("event: response.output_text.delta\ndata: {delta}\n\nevent: response.completed\ndata: {done}\n\n")
            }
            "google" => {
                let content = json!({"role": "model", "parts": [{"text": text}]});
                let candidate = json!({"content": content, "index": 0, "finishReason": "STOP"});
                format!("data: {}\n\n", json!({"candidates": [candidate]}))
            }
            "openrouter" => {
                let choice =
                    json!({"index": 0, "delta": {"content": text}, "finish_reason": "stop"});
                format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices": [choice]}))
            }
            other => panic!("no HTTP dialect for {other}"),
        };
        Self::status(200)
            .header("Content-Type", "text/event-stream")
            .body(body)
    }
}

/// 시나리오를 다 쓰면 듣기를 멈춘다(그 뒤 연결은 거부).
pub(crate) struct FakeServer {
    port: u16,
    requests: Arc<Mutex<Vec<String>>>,
}

impl FakeServer {
    pub(crate) fn start(steps: Vec<Step>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fake server");
        let port = listener.local_addr().expect("local addr").port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        thread::spawn(move || {
            for step in steps {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let request = read_request(&mut stream);
                seen.lock().unwrap_or_else(|e| e.into_inner()).push(request);
                // 클라이언트가 먼저 끊으면(취소·마감) 쓰기 실패는 시나리오의 일부다.
                let _ = respond(&mut stream, &step);
            }
        });
        Self { port, requests }
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    /// 받은 요청 원문(머리 + 본문).
    pub(crate) fn requests(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

/// 머리 끝까지 읽고 Content-Length 만큼 본문을 더 읽는다.
fn read_request(stream: &mut TcpStream) -> String {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1024];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        match stream.read(&mut byte) {
            Ok(0) | Err(_) => return String::from_utf8_lossy(&buf).into_owned(),
            Ok(n) => buf.extend_from_slice(&byte[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_lowercase();
    let len = head
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    while buf.len() < head_end + len {
        match stream.read(&mut byte) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&byte[..n]),
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn respond(stream: &mut TcpStream, step: &Step) -> std::io::Result<()> {
    thread::sleep(step.delay);
    if step.drop_conn {
        return Ok(());
    }
    let mut head = format!(
        "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n",
        step.status,
        step.body.len()
    );
    for (k, v) in &step.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    let (size, gap) = step
        .chunk
        .unwrap_or((step.body.len().max(1), Duration::ZERO));
    for piece in step.body.chunks(size) {
        stream.write_all(piece)?;
        stream.flush()?;
        thread::sleep(gap);
    }
    Ok(())
}
