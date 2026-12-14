// settings 로그인 세션 명령(spec F12 T12.4, design/connect.md V-7): `settings_login`·`settings_login_cancel`·
// `settings_login_code` 와 앱 전체에 하나뿐인 자리 `Logins`. commands.rs 의 하위 모듈(`#[path]`).
// 로그인 주소·코드는 로그·오류에 넣지 않는다(주소는 `url` 이벤트로만).
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use super::dto::AiOverview;
use super::login_commands::{cli_conn, run_unit};
use super::{build, join_error, os_ctx, short, Ctx};
use crate::ai::auth::cli_login::{Action, Event, Sessions};
use crate::ai::conn::short_name;
use crate::ai::StatusCache;
use crate::error::{AppError, ErrorCode};
use crate::settings::SettingsStore;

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
}

#[derive(Default)]
struct Turn {
    busy: bool,
    /// 앱이 끝나는 중: 새로 띄우지 않고 재확인(CLI 실행)도 하지 않는다.
    closed: bool,
}

impl Logins {
    fn turn(&self) -> MutexGuard<'_, Turn> {
        self.0.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 자리를 잡고 `start` 를 부른다. 이미 로그인·로그아웃이 돌고 있으면 E_TOO_MANY(login 최대 1개).
    /// `start` 를 락 안에서 부르는 이유: `close` 가 막 띄우는 세션을 놓치지 않게.
    pub(super) fn begin(
        &self,
        start: impl FnOnce(&Sessions) -> Result<(), AppError>,
    ) -> Result<Held, AppError> {
        let mut turn = self.turn();
        if turn.busy || turn.closed {
            let params = [("field", "login"), ("n", "1")];
            return Err(AppError::new(ErrorCode::TooMany, &params));
        }
        start(&self.0.sessions)?;
        turn.busy = true;
        Ok(Held(self.clone()))
    }

    /// `login:<연결>` 이 가리키는 도는 세션의 주소.
    pub(super) fn url(&self, target: &str) -> Option<String> {
        self.0.sessions.url(target.strip_prefix("login:")?)
    }

    /// 앱 종료: 새 시작을 막고 남은 로그인 프로세스를 모두 끝낸다.
    pub(crate) fn close(&self) {
        self.turn().closed = true;
        self.0.sessions.cancel_all();
    }
}

/// 잡은 자리. 패닉해도 놓인다.
pub(super) struct Held(Logins);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.turn().busy = false;
    }
}

/// CLI 로그인을 띄우고 바로 돌아온다(진행은 `on_event`). `switch_account` 면 로그아웃 뒤 로그인.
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
        let session = start(&logins, &provider, |s, conn, on| s.start(conn, action, on))?;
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
    logins.0.sessions.cancel(cli_conn(provider)?);
    Ok(())
}

pub(super) fn send_code(logins: &Logins, provider: &str, code: &str) -> Result<(), AppError> {
    logins.0.sessions.code(cli_conn(provider)?, code)
}

/// 띄운 로그인 하나: 연결·자리·세션 이벤트.
pub(super) struct Started {
    conn: &'static str,
    held: Held,
    events: Receiver<Event>,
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
    let on_event = Box::new(move |e| drop(tx.send(e)));
    let held = logins.begin(|s| run(s, conn, on_event))?;
    Ok(Started { conn, held, events })
}

/// `forward` 를 블로킹 스레드에서 돌린다. 패닉하면 자리는 `Held` 가 놓고 E_IPC `failed` 를 보낸다.
fn relay(app: AppHandle, session: Started, channel: Channel<LoginEvent>) {
    let on_panic = channel.clone();
    let worker = tauri::async_runtime::spawn_blocking(move || {
        let (store, cache) = (app.state::<SettingsStore>(), app.state::<StatusCache>());
        forward(&os_ctx(&store, &cache), session, &|e| send(&channel, e));
    });
    tauri::async_runtime::spawn(async move {
        if let Err(e) = worker.await {
            let error = join_error("login", &e);
            log::log!(target: "settings", error.level(), "login finished event=failed {}", error.for_log());
            send(&on_panic, LoginEvent::Failed(error));
        }
    });
}

/// 세션 이벤트를 화면 이벤트로 옮긴다. 끝나면 어떤 끝이든 재확인하고(`다른 계정으로 로그인` 은 앞 로그아웃만 되고
/// 끊길 수 있다), 자리를 비운 뒤 끝 이벤트를 보낸다(받자마자 다시 시작해도 거부되지 않게).
pub(super) fn forward(c: &Ctx, session: Started, emit: &dyn Fn(LoginEvent)) {
    let started = Instant::now();
    let Started { conn, held, events } = session;
    emit(LoginEvent::Started);
    let end = events.iter().find_map(|e| match e {
        Event::Url(url) => {
            emit(LoginEvent::Url { url });
            None
        }
        end => Some(end),
    });
    if held.0.turn().closed {
        return;
    }
    // 끝난 세션 스레드를 거둔다(남아 있으면 같은 연결의 다음 시작이 '도는 중' 으로 버려진다).
    held.0 .0.sessions.cancel(conn);
    let rows = c.cache.refresh_now();
    let last = match end {
        Some(Event::Finished) => match build(c, Some(&rows)) {
            Ok(overview) => LoginEvent::Finished {
                overview: Box::new(overview),
            },
            Err(e) => LoginEvent::Failed(e),
        },
        Some(Event::Cancelled) => LoginEvent::Cancelled,
        Some(Event::Expired) => LoginEvent::TimedOut,
        // 끝 이벤트 없이 끊김(None)은 세션 스레드 패닉이다.
        _ => {
            let params = [("provider", short_name(conn))];
            LoginEvent::Failed(AppError::new(ErrorCode::Login, &params))
        }
    };
    drop(held);
    let ms = started.elapsed().as_millis();
    log::info!(target: "settings", "login finished event={} provider={conn} ms={ms}", last.kind());
    emit(last);
}

/// 화면이 닫혀 채널이 끊기면 보낼 곳이 없다. 로그인은 끝까지 간다.
fn send(channel: &Channel<LoginEvent>, event: LoginEvent) {
    let kind = event.kind();
    if let Err(e) = channel.send(event) {
        log::warn!(target: "settings", "login event send failed event={kind} err={e}");
    }
}
