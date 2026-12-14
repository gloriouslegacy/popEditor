// settings 로그인·링크 명령(spec F12, design/connect.md V-7·공개 명령 표): `settings_logout`·`settings_open_link`.
// commands.rs 의 하위 모듈(`#[path]`), 같은 Ctx·블로킹 실행·종단 `finish`.
// 로그인 시작·취소·코드는 login_session.rs.
use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use log::Level;
use tauri::{AppHandle, Manager};

use super::login_session::{Logins, Turn};
use super::{blocking, build, ipc_error, join_error, short, Ctx, Overview};
use crate::ai::auth::cli_logout;
use crate::ai::links;
use crate::error::AppError;
use crate::platform;
use crate::settings::format_error;

/// 로그인·로그아웃 버튼이 있는 CLI 연결(claude·codex)만, 아니면 E_FORMAT.
pub(super) fn cli_conn(provider: &str) -> Result<&'static str, AppError> {
    (["claude", "codex"].into_iter().find(|c| *c == provider))
        .ok_or_else(|| format_error("provider", "claude"))
}

/// CLI 연결 로그아웃. 로그아웃 버튼이 없는 연결·모르는 id 는 E_FORMAT, 로그인·로그아웃이 도는 중이면 E_TOO_MANY,
/// 실패는 E_LOGIN(params `card`).
#[tauri::command]
pub(crate) async fn settings_logout(app: AppHandle, provider: String) -> Overview {
    let ctx = format!("provider={:?}", short(&provider));
    blocking(app, "logout", Level::Info, ctx, move |c| {
        logout(c, &provider, cli_logout::logout)
    })
    .await
}

/// 실패해도 CLI 쪽 로그인은 이미 풀렸을 수 있어 성공·실패 모두 재확인한 뒤 실패를 돌려준다.
/// 앱이 끝나는 중이면 `run` 이 취소되고 재확인(CLI 실행)도 하지 않는다.
/// 사용량 값은 앞뒤로 두 번 버린다: 도는 사이 앞 계정으로 끝난 조회가 남지 않게.
pub(super) fn logout(
    c: &Ctx,
    provider: &str,
    run: impl FnOnce(&str, Arc<AtomicBool>) -> Result<(), AppError>,
) -> Overview {
    let conn = cli_conn(provider)?;
    let _held = c.logins.begin(Turn::Logout, |_| Ok(()))?;
    c.usage.discard(conn);
    let result = run(conn, c.logins.closing());
    let rows = match c.logins.closed() {
        true => c.cache.snapshot(),
        false => Some(c.cache.refresh_now()),
    };
    c.usage.invalidate(conn);
    result?;
    build(c, rows.as_deref())
}

/// 고정 대상 이름의 주소를 기본 브라우저로 연다(화면은 주소를 넘기지 않는다). `login:<연결>` 은 도는 로그인의 주소.
/// 모르는 대상·주소 없음 E_FORMAT.
#[tauri::command]
pub(crate) async fn settings_open_link(app: AppHandle, target: String) -> Result<(), AppError> {
    let ctx = format!("target={:?}", short(&target));
    run_unit("open_link", ctx, move || {
        open_link(&app.state::<Logins>(), &target, platform::open_url)
    })
    .await
}

pub(super) fn open_link(
    logins: &Logins,
    target: &str,
    open: impl FnOnce(&str) -> io::Result<()>,
) -> Result<(), AppError> {
    let login_url = logins.url(target);
    let url = links::resolve(target, login_url.as_deref())
        .ok_or_else(|| format_error("target", "usage"))?;
    open(url).map_err(|e| ipc_error("open_link").with_cause(e))
}

/// 화면 값 없는 명령의 블로킹 실행과 종단 한 줄(`blocking`·`finish` 와 같은 규칙).
pub(super) async fn run_unit(
    op: &str,
    ctx: String,
    f: impl FnOnce() -> Result<(), AppError> + Send + 'static,
) -> Result<(), AppError> {
    let started = Instant::now();
    let result = tauri::async_runtime::spawn_blocking(f)
        .await
        .unwrap_or_else(|e| Err(join_error(op, &e)));
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(()) => log::info!(target: "settings", "{op} result=ok {ctx} ms={ms}"),
        Err(e) => {
            log::log!(target: "settings", e.level(), "{op} result=rejected {ctx} {} ms={ms}", e.for_log())
        }
    }
    result
}
