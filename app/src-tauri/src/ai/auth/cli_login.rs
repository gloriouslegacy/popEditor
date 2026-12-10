// ai auth cli_login: CLI 로그인 프로세스(design/connect.md V-7, spec F12 T12.4). 대상은 cli_plan, 로그아웃은 cli_logout.
// exec 의 '한 번 실행 후 출력 수집' 계약과 섞지 않는다: 로그인은 stdin 을 열어 둔 채 마감·취소까지 지켜본다.
// 이벤트는 콜백으로 넘긴다(명령·Channel 은 settings 몫).
use super::super::discover;
use super::super::workdir::WorkDir;
use super::cli_logout::logout_in;
use super::cli_plan::{check_code, conn_error, find_url, login_command, provider, Plan, ARGS};
use crate::error::{AppError, ErrorCode};
use crate::platform;
use std::collections::HashMap;
use std::fmt;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(10);
/// 자식이 끝난 뒤 남은 출력 줄을 볼 때까지 기다리는 상한(손자가 파이프를 쥐어도 끝을 미루지 않게).
const SETTLE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Login,
    /// `다른 계정으로 로그인`: 로그아웃 → 로그인을 한 세션에서 차례로(2026-12-10 사용자 확정).
    Relogin,
}

/// 세션 이벤트. `Url` 은 많아야 한 번, 나머지(끝 이벤트)는 정확히 한 번 마지막에.
#[derive(PartialEq, Eq)]
pub(crate) enum Event {
    /// https·그 CLI 허용 호스트·`linkUrlMaxBytes` 이하인 첫 주소.
    Url(String),
    /// 종료 코드 0. 호출자가 그 행 상태를 다시 확인한다.
    Finished,
    /// 종료 코드 0 아님·실행 실패·차례 로그아웃 실패.
    Failed,
    /// 마감 초과 → 트리 종료 → `로그인 필요`.
    Expired,
    /// 취소·앱 종료 → 트리 종료.
    Cancelled,
}

/// 주소는 로그인 상태값을 실을 수 있어 Debug(로그·단언 실패 문구)에 넣지 않는다.
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Url(_) => "Url(..)",
            Self::Finished => "Finished",
            Self::Failed => "Failed",
            Self::Expired => "Expired",
            Self::Cancelled => "Cancelled",
        })
    }
}

type Emit = Arc<dyn Fn(Event) + Send + Sync>;

/// 연결마다 로그인 세션 하나(boot manage·명령 경계는 settings 몫).
#[derive(Default)]
pub(crate) struct Sessions(Mutex<HashMap<&'static str, Arc<Session>>>);

impl Sessions {
    /// `on_event` 는 세션 내부 락을 쥔 채 불릴 수 있어 그 안에서 `Sessions` 를 부르지 않는다.
    pub(crate) fn start(
        &self,
        conn: &str,
        action: Action,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<(), AppError> {
        let plan = Plan::find(conn, discover::locate)?;
        self.start_with(plan, action, Arc::new(on_event));
        Ok(())
    }

    /// 그 연결 세션이 이미 돌고 있으면 새로 띄우지 않는다(같은 요청 두 번 → 한 건).
    fn start_with(&self, plan: Plan, action: Action, emit: Emit) {
        let mut map = lock(&self.0);
        let conn = plan.conn;
        if map.get(conn).is_some_and(|s| !s.ended()) {
            log::debug!(target: "ai", "cli login already running conn={conn}");
            return;
        }
        let session = Arc::new(Session::new(plan, emit));
        let worker = Arc::clone(&session);
        *lock(&session.worker) = Some(thread::spawn(move || worker.run(action)));
        map.insert(conn, session);
    }

    /// 붙여넣은 코드를 그 세션 stdin 에 `code\n` 으로 쓴다(세션당 `cliLoginCodeMaxWrites` 번·누적 바이트까지).
    /// 코드는 로그·오류에 넣지 않는다.
    pub(crate) fn code(&self, conn: &str, code: &str) -> Result<(), AppError> {
        let conn = ARGS.iter().find(|a| a.0 == conn).ok_or_else(conn_error)?.0;
        check_code(code)?;
        let no_session = || AppError::new(ErrorCode::Login, &provider(conn));
        let session = lock(&self.0).get(conn).cloned().ok_or_else(no_session)?;
        // stdin 락 밖에서 쓴다(`sent` 락이 쓰기를 차례로 세운다): 읽지 않는 CLI 에 막혀도 세션 끝이 기다리지 않는다.
        let pipe = lock(&session.stdin).clone().ok_or_else(no_session)?;
        let mut sent = lock(&session.sent);
        let (writes, bytes) = (sent.0 + 1, sent.1 + code.len() + 1);
        let limits = popeditor_core::limits::get();
        let max_writes = limits.cli_login_code_max_writes;
        if writes > max_writes || bytes > max_writes * (limits.cli_login_code_max_chars + 1) {
            let why = format!("login code cap reached conn={conn} writes={}", sent.0);
            return Err(no_session().with_cause(why));
        }
        *sent = (writes, bytes);
        let mut pipe = &*pipe;
        (pipe.write_all(code.as_bytes()))
            .and_then(|()| pipe.write_all(b"\n"))
            .and_then(|()| pipe.flush())
            .map_err(|e| {
                no_session().with_cause(format!(
                    "login code write failed conn={conn} error_kind={:?}",
                    e.kind()
                ))
            })?;
        log::debug!(target: "ai", "cli login code sent conn={conn}");
        Ok(())
    }

    /// 트리를 죽이고 세션 스레드가 끝날 때까지 기다린다.
    pub(crate) fn cancel(&self, conn: &str) {
        let session = lock(&self.0).remove(conn);
        if let Some(s) = session {
            s.stop(conn);
        }
    }

    /// 앱 종료 때 남은 세션을 모두 끝낸다.
    pub(crate) fn cancel_all(&self) {
        let all: Vec<_> = lock(&self.0).drain().collect();
        for (conn, s) in all {
            s.stop(conn);
        }
    }

    /// 도는 세션이 얻은 로그인 주소(끝난 세션은 None). 화면 링크로 열 때는 `links::resolve("login:<연결>", ..)` 를 거친다.
    pub(crate) fn url(&self, conn: &str) -> Option<String> {
        let session = lock(&self.0).get(conn).cloned()?;
        let shown = lock(&session.shown);
        shown.url.clone().filter(|_| !shown.ended)
    }
}

/// 보낸 주소와 끝 이벤트 여부. 한 락으로 묶어 `Url` 이 끝 이벤트 뒤에 나가지 않게 한다.
#[derive(Default)]
struct Shown {
    url: Option<String>,
    ended: bool,
}

struct Session {
    plan: Plan,
    emit: Emit,
    /// 끝나면 None(코드를 더 받지 않음). 쓰는 쪽은 복제본으로 락 밖에서 쓴다.
    stdin: Mutex<Option<Arc<ChildStdin>>>,
    /// 지금까지 쓴 코드 (횟수, 바이트).
    sent: Mutex<(usize, usize)>,
    /// stdout·stderr 가 나눠 쓰는 남은 바이트(`cliLoginOutputMaxBytes` 부터).
    budget: Mutex<usize>,
    cancel: Arc<AtomicBool>,
    shown: Mutex<Shown>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl Session {
    fn new(plan: Plan, emit: Emit) -> Self {
        Self {
            plan,
            emit,
            stdin: Mutex::default(),
            sent: Mutex::default(),
            budget: Mutex::new(popeditor_core::limits::get().cli_login_output_max_bytes),
            cancel: Arc::default(),
            shown: Mutex::default(),
            worker: Mutex::default(),
        }
    }

    fn ended(&self) -> bool {
        lock(&self.worker)
            .as_ref()
            .is_none_or(JoinHandle::is_finished)
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn stop(&self, conn: &str) {
        self.cancel.store(true, Ordering::Relaxed);
        let worker = lock(&self.worker).take();
        if worker.is_some_and(|w| w.join().is_err()) {
            log::error!(target: "ai", "cli login worker panicked conn={conn}");
        }
    }

    /// 세션 스레드. 끝 이벤트를 한 번 보내기 전에 stdin 을 닫는다. 이 줄이 세션의 종단 기록이다.
    fn run(self: Arc<Self>, action: Action) {
        let start = Instant::now();
        let (end, why) = match WorkDir::create() {
            Ok(dir) => self.attempt(action, dir.path()),
            Err(e) => (Event::Failed, format!("work dir error_kind={:?}", e.kind())),
        };
        lock(&self.stdin).take();
        lock(&self.shown).ended = true;
        let (conn, ms) = (self.plan.conn, start.elapsed().as_millis());
        let line = format!(
            "cli login ended conn={conn} action={action:?} end={end:?} why={why} elapsed_ms={ms}"
        );
        match end {
            Event::Finished | Event::Cancelled => log::info!(target: "ai", "{line}"),
            _ => log::warn!(target: "ai", "{line}"),
        }
        (self.emit)(end);
    }

    fn attempt(self: &Arc<Self>, action: Action, cwd: &Path) -> (Event, String) {
        if action == Action::Relogin {
            if let Err(e) = logout_in(&self.plan, cwd, Some(Arc::clone(&self.cancel))) {
                let end = if self.cancelled() {
                    Event::Cancelled
                } else {
                    Event::Failed
                };
                return (end, format!("logout {}", e.for_log()));
            }
        }
        if self.cancelled() {
            return (Event::Cancelled, "before login".to_owned());
        }
        let mut tree = match login_command(&self.plan, cwd).spawn() {
            Ok(c) => Tree(c),
            Err(e) => return (Event::Failed, format!("spawn error_kind={:?}", e.kind())),
        };
        let child = &mut tree.0;
        *lock(&self.stdin) = child.stdin.take().map(Arc::new);
        let pipes: [Box<dyn Read + Send>; 2] = [
            Box::new(child.stdout.take().expect("stdout piped")),
            Box::new(child.stderr.take().expect("stderr piped")),
        ];
        let readers = pipes.map(|p| self.reader(p));
        self.watch(child, &readers)
    }

    fn watch(&self, child: &mut Child, readers: &[JoinHandle<()>]) -> (Event, String) {
        let (start, deadline) = (Instant::now(), self.plan.login_deadline);
        let status = loop {
            let end = match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if self.cancelled() => (Event::Cancelled, "cancelled".to_owned()),
                Ok(None) if start.elapsed() >= deadline => (Event::Expired, "deadline".to_owned()),
                Ok(None) => {
                    thread::sleep(POLL);
                    continue;
                }
                Err(e) => (Event::Failed, format!("wait error_kind={:?}", e.kind())),
            };
            return kill(child, end);
        };
        let grace = Instant::now();
        while !readers.iter().all(JoinHandle::is_finished) && grace.elapsed() < SETTLE {
            thread::sleep(POLL);
        }
        let end = if status.success() {
            Event::Finished
        } else {
            Event::Failed
        };
        (end, format!("exit={:?}", status.code()))
    }

    /// 줄마다 허용 주소를 찾아 첫 번째만 보관·`Url` 이벤트로 보낸다. 주소 원문은 로그에 넣지 않는다.
    fn reader(self: &Arc<Self>, src: impl Read + Send + 'static) -> JoinHandle<()> {
        let (session, conn) = (Arc::clone(self), self.plan.conn);
        thread::spawn(move || {
            let read = read_lines(src, &session.budget, |line| {
                let Some(url) = find_url(conn, line) else {
                    return;
                };
                let mut shown = lock(&session.shown);
                if !shown.ended && shown.url.is_none() {
                    shown.url = Some(url.to_owned());
                    log::debug!(target: "ai", "cli login url found conn={conn}");
                    (session.emit)(Event::Url(url.to_owned()));
                }
            });
            if let Err(e) = read {
                log::warn!(target: "ai", "cli login output read failed conn={conn} error_kind={:?}", e.kind());
            }
        })
    }
}

/// 워커가 패닉해도 트리를 남기지 않는다(정상 경로는 `watch` 가 거두거나 죽인다).
struct Tree(Child);

impl Drop for Tree {
    fn drop(&mut self) {
        let killed = thread::panicking().then(|| platform::kill_tree(&mut self.0));
        if let Some(Err(e)) = killed {
            log::error!(target: "ai", "cli login kill after panic failed error_kind={:?}", e.kind());
        }
    }
}

fn kill(child: &mut Child, (end, why): (Event, String)) -> (Event, String) {
    match platform::kill_tree(child) {
        Ok(()) => (end, why),
        Err(e) => (end, format!("{why}, kill failed error_kind={:?}", e.kind())),
    }
}

/// 줄마다 `on`. 두 스트림이 `budget` 바이트를 나눠 쓰고, 다 쓰면 나머지는 읽어서 버린다.
fn read_lines(src: impl Read, budget: &Mutex<usize>, mut on: impl FnMut(&str)) -> io::Result<()> {
    let mut src = BufReader::new(src);
    let mut line = Vec::new();
    loop {
        let left = *lock(budget);
        if left == 0 {
            io::copy(&mut src, &mut io::sink())?;
            return Ok(());
        }
        line.clear();
        let n = (&mut src).take(left as u64).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        let mut left = lock(budget);
        *left = left.saturating_sub(n);
        drop(left);
        on(&String::from_utf8_lossy(&line));
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "cli_login_tests.rs"]
mod tests;
