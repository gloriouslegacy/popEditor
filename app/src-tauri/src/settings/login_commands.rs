// settings 로그인·링크 명령(spec F12, design/connect.md V-7·공개 명령 표): `settings_logout`·`settings_open_link`.
// commands.rs 의 하위 모듈(`#[path]`), 같은 Ctx·블로킹 실행·종단 `finish`.
use std::io;
use std::time::Instant;

use log::Level;
use tauri::AppHandle;

use super::{blocking, build, ipc_error, join_error, short, Ctx, Overview};
use crate::ai::auth::cli_logout;
use crate::ai::links;
use crate::error::AppError;
use crate::platform;
use crate::settings::format_error;

/// CLI 연결 로그아웃. 로그아웃 버튼이 없는 연결·모르는 id 는 E_FORMAT, 실패는 E_LOGIN(params `card`).
#[tauri::command]
pub(crate) async fn settings_logout(app: AppHandle, provider: String) -> Overview {
    let ctx = format!("provider={:?}", short(&provider));
    blocking(app, "logout", Level::Info, ctx, move |c| {
        logout(c, &provider, cli_logout::logout)
    })
    .await
}

/// 실패해도 CLI 쪽 로그인은 이미 풀렸을 수 있어 성공·실패 모두 재확인한 뒤 실패를 돌려준다.
pub(super) fn logout(
    c: &Ctx,
    provider: &str,
    run: impl FnOnce(&str) -> Result<(), AppError>,
) -> Overview {
    if !matches!(provider, "claude" | "codex") {
        return Err(format_error("provider", "claude"));
    }
    let result = run(provider);
    let rows = c.cache.refresh_now();
    result?;
    build(c, Some(&rows))
}

/// 고정 대상 이름의 주소를 기본 브라우저로 연다(화면은 주소를 넘기지 않는다). 모르는 대상 E_FORMAT.
#[tauri::command]
pub(crate) async fn settings_open_link(target: String) -> Result<(), AppError> {
    let started = Instant::now();
    let name = short(&target);
    let result =
        tauri::async_runtime::spawn_blocking(move || open_link(&target, platform::open_url))
            .await
            .unwrap_or_else(|e| Err(join_error("open_link", &e)));
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(()) => log::info!(target: "settings", "open_link result=ok target={name:?} ms={ms}"),
        Err(e) => {
            log::log!(target: "settings", e.level(), "open_link result=rejected target={name:?} {} ms={ms}", e.for_log())
        }
    }
    result
}

pub(super) fn open_link(
    target: &str,
    open: impl FnOnce(&str) -> io::Result<()>,
) -> Result<(), AppError> {
    let url = links::resolve(target, None).ok_or_else(|| format_error("target", "usage"))?;
    open(url).map_err(|e| ipc_error("open_link").with_cause(e))
}
