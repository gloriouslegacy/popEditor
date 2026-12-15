// settings 로그인 세션 명령(spec F12 T12.4, design/connect.md V-7): `settings_login`·`settings_login_cancel`·
// `settings_login_code` 와 앱 전체에 하나뿐인 자리 `Logins`. commands.rs 의 하위 모듈(`#[path]`).
// 로그인 주소·코드는 로그·오류에 넣지 않는다(주소는 `url` 이벤트로만).
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use super::dto::AiOverview;
use super::login_commands::{cli_conn, open_login, run_unit, start_openrouter, OPENROUTER};
use super::{build, join_error, os_ctx, short, Ctx};
use crate::ai::auth::cli_login::{Action, Event, Sessions};
use crate::ai::auth::openrouter;
use crate::ai::conn::short_name;
use crate::ai::usage::UsageCache;
use crate::ai::{StatusCache, StatusRow};
use crate::error::{AppError, ErrorCode};
use crate::platform;
use crate::settings::SettingsStore;

/// 앱 종료가 도는 로그아웃의 정리를 기다리는 상한(보통 수십 ms, 재확인 중이면 이만큼 늦을 수 있다).
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// 화면으로 가는 로그인 이벤트. 끝 이벤트(url 다음)는 정확히 한 번이고 늘 상태 재확인 뒤다.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum LoginEvent {
    Started,
    Url {
        url: String,
    },
    Finished {
        overview: Box<AiOverview>,
    },
    /// `{code, message, params}` 로 펼쳐 실린다.
    Failed(AppError),
    Cancelled,
    TimedOut,
}

impl LoginEvent {
    /// 로그 칸용 이름(serde tag 와 같음).
    fn kind(&self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Url { .. } => "url",
            Self::Finished { .. } => "finished",
            Self::Failed(_) => "failed",
            Self::Cancelled => "cancelled",
            Self::TimedOut => "timedOut",
        }
    }
}

type OnEvent = Box<dyn Fn(Event) + Send + Sync>;

/// 로그인·로그아웃 자리(앱 전체에 하나, boot 가 manage). 복제본은 같은 자리를 가리킨다.
#[derive(Clone, Default)]
pub(crate) struct Logins(Arc<Inner>);

#[derive(Default)]
struct Inner {
    sessions: Sessions,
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
pub(super) struct Held(Logins);

impl Drop for Held {
    fn drop(&mut self) {
        *self.0.turn() = Turn::Free;
        self.0 .0.freed.notify_all();
    }
}

/// 로그인을 띄우고 바로 돌아온다(진행은 `on_event`). CLI 는 `switch_account` 면 로그아웃 뒤 로그인,
/// OpenRouter 는 `switch_account` 와 상관없이 새 키를 받아 바꿔 저장한다.
#[tauri::command]
pub(crate) async fn settings_login(
    app: AppHandle,
    provider: String,
    switch_account: bool,
    on_event: Channel<LoginEvent>,
) -> Result<(), AppError> {
    let ctx = format!("provider={:?} switch={switch_account}", short(&provider));
    let action = match switch_account {
        true => Action::Relogin,
        false => Action::Login,
    };
    run_unit("login", ctx, move || {
        let logins = app.state::<Logins>();
        let session = match provider.as_str() {
            OPENROUTER => start_openrouter(&logins, |cancel| {
                openrouter::login(cancel, |url| open_login(url, platform::open_url))
            })?,
            _ => start(&logins, &provider, |s, conn, on| s.start(conn, action, on))?,
        };
        relay(app.clone(), session, on_event);
        Ok(())
    })
    .await
}

/// 도는 로그인을 끝낸다(프로세스 트리 종료). 도는 것이 없으면 아무것도 안 한다. 끝은 `cancelled` 이벤트로 알린다.
#[tauri::command]
pub(crate) async fn settings_login_cancel(
    app: AppHandle,
    provider: String,
) -> Result<(), AppError> {
    let ctx = format!("provider={:?}", short(&provider));
    run_unit("login_cancel", ctx, move || {
        cancel(&app.state::<Logins>(), &provider)
    })
    .await
}

/// 브라우저가 보여 준 코드를 도는 로그인에 넘긴다. 형식 밖 E_FORMAT, 도는 로그인 없음·횟수 초과 E_LOGIN.
#[tauri::command]
pub(crate) async fn settings_login_code(
    app: AppHandle,
    provider: String,
    code: String,
) -> Result<(), AppError> {
    let ctx = format!("provider={:?}", short(&provider));
    run_unit("login_code", ctx, move || {
        send_code(&app.state::<Logins>(), &provider, &code)
    })
    .await
}

pub(super) fn cancel(logins: &Logins, provider: &str) -> Result<(), AppError> {
    match provider {
        OPENROUTER => logins.http_cancel().store(true, Ordering::Relaxed),
        _ => logins.0.sessions.cancel(cli_conn(provider)?),
    }
    Ok(())
}

pub(super) fn send_code(logins: &Logins, provider: &str, code: &str) -> Result<(), AppError> {
    logins.0.sessions.code(cli_conn(provider)?, code)
}

/// 띄운 로그인 하나: 연결·자리·세션 이벤트(OpenRouter 는 끝 결과 하나, 오류도 실린다).
pub(super) struct Started {
    pub(super) conn: &'static str,
    pub(super) held: Held,
    pub(super) events: Receiver<Result<Event, AppError>>,
}

/// 세션 스레드는 이벤트를 넘기기만 한다: 오래 걸리는 재확인이 그 스레드를 잡으면 취소·앱 종료가 기다리게 된다.
pub(super) fn start(
    logins: &Logins,
    provider: &str,
    run: impl FnOnce(&Sessions, &'static str, OnEvent) -> Result<(), AppError>,
) -> Result<Started, AppError> {
    let conn = cli_conn(provider)?;
    let (tx, events) = mpsc::channel();
    // 받는 쪽이 먼저 사라지는 경우는 패닉뿐이고 그 실패는 `relay` 가 알린다.
    let on_event = Box::new(move |e| drop(tx.send(Ok(e))));
    let held = logins.begin(Turn::Login(conn), |s| run(s, conn, on_event))?;
    Ok(Started { conn, held, events })
}

/// `forward` 를 블로킹 스레드에서 돌린다. 패닉하면 자리는 `Held` 가 놓고 E_IPC `failed` 를 보낸다.
fn relay(app: AppHandle, session: Started, channel: Channel<LoginEvent>) {
    let (on_panic, conn) = (channel.clone(), session.conn);
    let worker = tauri::async_runtime::spawn_blocking(move || {
        let (store, cache) = (app.state::<SettingsStore>(), app.state::<StatusCache>());
        let (logins, usage) = (app.state::<Logins>(), app.state::<UsageCache>());
        forward(&os_ctx(&store, &cache, &logins, &usage), session, &|e| {
            send(&channel, conn, e)
        });
    });
    tauri::async_runtime::spawn(async move {
        if let Err(e) = worker.await {
            let error = join_error("login", &e);
            log::log!(target: "settings", error.level(), "login finished event=failed {}", error.for_log());
            send(&on_panic, conn, LoginEvent::Failed(error));
        }
    });
}

/// 세션 이벤트를 화면 이벤트로 옮긴다. 끝나면 어떤 끝이든 재확인하고(`다른 계정으로 로그인` 은 앞 로그아웃만 되고
/// 끊길 수 있다), 자리를 비운 뒤 끝 이벤트를 만들어 보낸다(받자마자 다시 시작해도 거부되지 않고, 실린 상태가
/// `loggingIn` 으로 남지 않게). 사용량 값은 `logout` 처럼 앞뒤로 두 번 버린다.
/// OpenRouter 는 CLI 상태가 바뀌지 않아 재확인 없이 지금 캐시로 만들고, 키가 바뀌었으니 사용량은 `discard` 한다.
pub(super) fn forward(c: &Ctx, session: Started, emit: &dyn Fn(LoginEvent)) {
    let started = Instant::now();
    let Started { conn, held, events } = session;
    c.usage.discard(conn);
    emit(LoginEvent::Started);
    let end = events.iter().find_map(|e| match e {
        Ok(Event::Url(url)) => {
            emit(LoginEvent::Url { url });
            None
        }
        end => Some(end),
    });
    if held.0.closed() {
        return;
    }
    // 끝난 세션 스레드를 거둔다(남아 있으면 같은 연결의 다음 시작이 '도는 중' 으로 버려진다).
    held.0 .0.sessions.cancel(conn);
    // 자리를 비우기 전에 버린다: 비운 뒤 시작한 새 계정의 조회를 취소하지 않게.
    let rows = match conn {
        OPENROUTER => {
            c.usage.invalidate(conn);
            c.cache.snapshot()
        }
        _ => {
            let rows = c.cache.refresh_now();
            c.usage.invalidate(conn);
            Some(rows)
        }
    };
    drop(held);
    let last = last_event(c, conn, end, rows.as_deref());
    let ms = started.elapsed().as_millis();
    let (level, why) = match &last {
        LoginEvent::Failed(e) => (e.level(), format!(" {}", e.for_log())),
        _ => (log::Level::Info, String::new()),
    };
    log::log!(target: "settings", level, "login finished event={} provider={conn}{why} ms={ms}", last.kind());
    emit(last);
}

fn last_event(
    c: &Ctx,
    conn: &'static str,
    end: Option<Result<Event, AppError>>,
    rows: Option<&[StatusRow]>,
) -> LoginEvent {
    match end {
        Some(Ok(Event::Finished)) => {
            build(c, rows).map_or_else(LoginEvent::Failed, |o| LoginEvent::Finished {
                overview: Box::new(o),
            })
        }
        Some(Ok(Event::Cancelled)) => LoginEvent::Cancelled,
        Some(Ok(Event::Expired)) => LoginEvent::TimedOut,
        Some(Err(e)) => LoginEvent::Failed(e),
        // CLI 실패, 또는 끝 이벤트 없이 끊김(None, 세션 스레드 패닉).
        _ => {
            let params = [("provider", short_name(conn))];
            LoginEvent::Failed(AppError::new(ErrorCode::Login, &params))
        }
    }
}

/// 화면이 닫혀 채널이 끊기면 보낼 곳이 없다. 로그인은 끝까지 간다.
/// 오류 원문은 로그에 넣지 않는다(보내던 값인 로그인 주소가 실릴 수 있다).
fn send(channel: &Channel<LoginEvent>, conn: &str, event: LoginEvent) {
    let kind = event.kind();
    if channel.send(event).is_err() {
        log::warn!(target: "settings", "login event send failed event={kind} provider={conn}");
    }
}
