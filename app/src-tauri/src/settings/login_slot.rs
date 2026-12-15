// settings 로그인·로그아웃 자리(design/connect.md V-7): 앱 전체에 하나뿐인 `Logins` 와 잡은 자리 `Held`.
// commands.rs 의 하위 모듈(`#[path]`), 세션 명령은 login_session.rs.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::ai::auth::cli_login::Sessions;
use crate::error::{AppError, ErrorCode};

/// 앱 종료가 도는 로그아웃의 정리를 기다리는 상한(보통 수십 ms, 재확인 중이면 이만큼 늦을 수 있다).
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// 로그인·로그아웃 자리(앱 전체에 하나, boot 가 manage). 복제본은 같은 자리를 가리킨다.
#[derive(Clone, Default)]
pub(crate) struct Logins(pub(super) Arc<Inner>);

#[derive(Default)]
pub(super) struct Inner {
    pub(super) sessions: Sessions,
    turn: Mutex<Turn>,
    freed: Condvar,
    /// 앱이 끝나는 중: 새로 띄우지 않고 재확인(CLI 실행)도 하지 않는다. 도는 로그아웃은 이것을 보고 끝난다.
    closing: Arc<AtomicBool>,
    /// OpenRouter 로그인 취소(`Sessions` 밖이라 따로). 취소·앱 종료가 세운다.
    http_cancel: AtomicBool,
}

/// 자리를 잡은 일.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Turn {
    #[default]
    Free,
    Login(&'static str),
    Logout,
}

impl Logins {
    fn turn(&self) -> MutexGuard<'_, Turn> {
        self.0.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `work` 로 자리를 잡고 `start` 를 부른다. 이미 로그인·로그아웃이 돌고 있으면 E_TOO_MANY(login 최대 1개).
    /// `start` 를 락 안에서 부르는 이유: `close` 가 막 띄우는 세션을 놓치지 않게.
    pub(super) fn begin(
        &self,
        work: Turn,
        start: impl FnOnce(&Sessions) -> Result<(), AppError>,
    ) -> Result<Held, AppError> {
        let mut turn = self.turn();
        if *turn != Turn::Free || self.closed() {
            let params = [("field", "login"), ("n", "1")];
            return Err(AppError::new(ErrorCode::TooMany, &params));
        }
        start(&self.0.sessions)?;
        *turn = work;
        Ok(Held(self.clone()))
    }

    /// 로그인 중인 연결(끝난 뒤 재확인까지).
    pub(super) fn logging_in(&self) -> Option<&'static str> {
        match *self.turn() {
            Turn::Login(conn) => Some(conn),
            _ => None,
        }
    }

    /// 로그인이나 로그아웃이 도는 중인가(끝난 뒤 재확인까지).
    pub(super) fn busy(&self) -> bool {
        *self.turn() != Turn::Free
    }

    pub(super) fn closed(&self) -> bool {
        self.0.closing.load(Ordering::Relaxed)
    }

    /// 앱 종료 때 서는 취소 플래그.
    pub(super) fn closing(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.0.closing)
    }

    pub(super) fn http_cancel(&self) -> &AtomicBool {
        &self.0.http_cancel
    }

    /// `login:<연결>` 이 가리키는 도는 세션의 주소.
    pub(super) fn url(&self, target: &str) -> Option<String> {
        self.0.sessions.url(target.strip_prefix("login:")?)
    }

    /// 앱 종료: 새 시작을 막고 남은 로그인·로그아웃 프로세스를 모두 끝낸다.
    /// 로그아웃은 그 명령 스레드가 프로세스를 거두므로 자리가 빌 때까지 `CLOSE_WAIT` 안에서 기다린다.
    pub(crate) fn close(&self) {
        let turn = self.turn();
        self.0.closing.store(true, Ordering::Relaxed);
        self.0.http_cancel.store(true, Ordering::Relaxed);
        let logging_out = |t: &mut Turn| *t == Turn::Logout;
        let (turn, wait) = (self.0.freed)
            .wait_timeout_while(turn, CLOSE_WAIT, logging_out)
            .unwrap_or_else(PoisonError::into_inner);
        drop(turn);
        if wait.timed_out() {
            log::warn!(target: "settings", "exit while logout still running wait_ms={}", CLOSE_WAIT.as_millis());
        }
        self.0.sessions.cancel_all();
    }
}

/// 잡은 자리. 패닉해도 놓인다.
pub(super) struct Held(pub(super) Logins);

impl Drop for Held {
    fn drop(&mut self) {
        *self.0.turn() = Turn::Free;
        self.0 .0.freed.notify_all();
    }
}
