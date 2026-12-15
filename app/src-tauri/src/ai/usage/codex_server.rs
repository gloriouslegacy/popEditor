// ai usage codex_server: 토큰 조회를 쓸 수 없을 때 공식 `codex app-server` 에 사용량을 묻는다(spec F13).
// 줄마다 JSON 하나. 보내는 메서드는 initialize·initialized·account/rateLimits/read 셋뿐이다.
use super::codex::{self, CodexUsage};
use super::Failure;
use crate::ai::workdir::WorkDir;
use crate::ai::{discover, exec, CODEX};
use crate::platform;
use popeditor_core::limits;
use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const ARGS: [&str; 1] = ["app-server"];
/// 취소·마감 확인 간격.
const POLL: Duration = Duration::from_millis(10);
const INITIALIZE: u64 = 1;
const READ_LIMITS: u64 = 2;
/// 로그인이 없거나 거절됐다는 오류 문구(소문자) [추정 — 단계 7].
const AUTH_PHRASES: [&str; 5] = [
    "authentication required",
    "401 unauthorized",
    "not logged in",
    "could not be refreshed",
    "sign in again",
];

type Line = Result<Vec<u8>, Failure>;

/// 조회 한 번. 어떻게 끝나든 서버 트리를 죽인다.
pub(super) fn fetch(cancel: Arc<AtomicBool>) -> Result<CodexUsage, Failure> {
    let deadline = Duration::from_secs(limits::get().usage_app_server_deadline_secs);
    fetch_with(discover::locate, &codex::home()?, deadline, &cancel)
}

/// `home` 은 토큰 조회가 읽는 폴더와 같은 절대 경로로, `CODEX_HOME` 으로 넘긴다.
fn fetch_with(
    locate: impl Fn(&str) -> Option<PathBuf>,
    home: &Path,
    deadline: Duration,
    cancel: &AtomicBool,
) -> Result<CodexUsage, Failure> {
    let end = Instant::now() + deadline;
    let program = locate(CODEX.command).ok_or(Failure::Missing)?;
    let work = WorkDir::create().map_err(|e| Failure::Exec(e.kind()))?;
    let mut cmd = exec::base_command(&program, work.path());
    cmd.args(ARGS)
        .env("CODEX_HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    platform::prepare_child(&mut cmd);
    let mut server = Server(cmd.spawn().map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => Failure::Missing,
        kind => Failure::Exec(kind),
    })?);
    let lines = read_lines(server.0.stdout.take().expect("stdout piped"));

    let client = json!({ "name": "popEditor", "version": env!("CARGO_PKG_VERSION") });
    server.send(&json!({
        "method": "initialize", "id": INITIALIZE, "params": { "clientInfo": client }
    }))?;
    answer(&lines, INITIALIZE, end, cancel)?;
    server.send(&json!({ "method": "initialized", "params": {} }))?;
    server.send(&json!({ "method": "account/rateLimits/read", "id": READ_LIMITS }))?;
    parse(&answer(&lines, READ_LIMITS, end, cancel)?).ok_or(Failure::Unreadable)
}

/// 떠 있는 서버. stdin 은 이 값이 쥐고 있어 죽일 때까지 열려 있다.
struct Server(Child);

impl Server {
    fn send(&mut self, message: &Value) -> Result<(), Failure> {
        let stdin = self.0.stdin.as_mut().expect("stdin piped");
        stdin
            .write_all(format!("{message}\n").as_bytes())
            .map_err(|e| Failure::Exec(e.kind()))
    }
}

/// 스스로 끝난 서버도 여기서 처음 거둔다: 그 전까지 pid 가 남아 있어 손자까지 한 번에 죽일 수 있다.
impl Drop for Server {
    fn drop(&mut self) {
        if let Err(e) = platform::kill_tree(&mut self.0) {
            log::warn!(target: "ai", "usage server kill failed conn=codex error_kind={:?}", e.kind());
        }
    }
}

/// 출력을 한 줄씩 넘긴다. 모두 합쳐 상한을 넘으면 `TooLarge` 를 넘기고 그만 읽는다.
fn read_lines(stdout: impl Read + Send + 'static) -> Receiver<Line> {
    let max = limits::get().usage_output_max_bytes;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut src = BufReader::new(stdout.take(max as u64 + 1));
        let mut total = 0;
        loop {
            let mut bytes = Vec::new();
            let line = match src.read_until(b'\n', &mut bytes) {
                Ok(0) => return,
                Ok(n) => {
                    total += n;
                    if total > max {
                        Err(Failure::TooLarge)
                    } else {
                        Ok(bytes)
                    }
                }
                Err(e) => Err(Failure::Exec(e.kind())),
            };
            let last = line.is_err();
            if tx.send(line).is_err() || last {
                return;
            }
        }
    });
    rx
}

/// `id` 요청의 응답이 올 때까지 다른 줄은 건너뛴다.
fn answer(
    lines: &Receiver<Line>,
    id: u64,
    end: Instant,
    cancel: &AtomicBool,
) -> Result<Value, Failure> {
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Failure::Cancelled);
        }
        if Instant::now() >= end {
            return Err(Failure::Timeout);
        }
        match lines.recv_timeout(POLL) {
            Ok(line) => {
                if let Some(reply) = reply(&line?, id) {
                    return reply;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(Failure::Unreadable),
        }
    }
}

/// `id` 요청의 응답이면 결과나 실패. 서버가 보내는 요청도 같은 id 를 쓸 수 있어 `method` 가 있으면 응답이 아니다.
fn reply(line: &[u8], id: u64) -> Option<Result<Value, Failure>> {
    let mut message: Value = serde_json::from_slice(line).ok()?;
    if message["id"].as_u64() != Some(id) || message.get("method").is_some() {
        return None;
    }
    let Some(error) = message.get("error") else {
        return Some(Ok(message["result"].take()));
    };
    let text = error["message"].as_str().unwrap_or_default().to_lowercase();
    Some(Err(if AUTH_PHRASES.iter().any(|p| text.contains(p)) {
        Failure::Unauthorized
    } else {
        Failure::Unreadable
    }))
}

/// 창 길이·계정 종류 규칙이 토큰 조회와 같으므로 그 응답 모양으로 옮겨 같은 해석을 쓴다.
fn parse(result: &Value) -> Option<CodexUsage> {
    let limits = &result["rateLimits"];
    let window = |w: &Value| {
        let secs = w["windowDurationMins"]
            .as_u64()
            .and_then(|mins| mins.checked_mul(60));
        json!({
            "used_percent": w["usedPercent"], "limit_window_seconds": secs, "reset_at": w["resetsAt"]
        })
    };
    let body = json!({
        "rate_limit": {
            "primary_window": window(&limits["primary"]),
            "secondary_window": window(&limits["secondary"]),
        },
        "plan_type": limits["planType"],
    });
    codex::parse_usage(body.to_string().as_bytes())
}

#[cfg(test)]
#[path = "codex_server_tests.rs"]
mod tests;
