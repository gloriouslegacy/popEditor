// assets 명령: `assets_import`·`assets_paste`·`assets_clear_tmp`·`assets_retain_tmp` 와 블로킹 실행·종단 로그 한 줄.
use std::time::Instant;

use tauri::ipc::Request;
use tauri::{AppHandle, Manager};

use super::{clipboard, import, upload_args, Imported, TmpAssets};
use crate::error::{AppError, ErrorCode};

/// 첨부 하나 가져오기. 본문 = 파일 바이트(raw), 헤더 = `x-file-name`. 실패는 그 파일만 거부한다.
#[tauri::command]
pub(crate) async fn assets_import(
    app: AppHandle,
    request: Request<'_>,
) -> Result<Imported, AppError> {
    let (name, body) = upload_args(request.headers(), request.body());
    let size = body.as_ref().map_or(0, |b| b.len());
    let ctx = format!("name={name:?} bytes={size}");
    let bytes = match body {
        Ok(bytes) => bytes.to_vec(),
        Err(e) => return finish("import", &ctx, Instant::now(), Err(e), |_| String::new()),
    };
    let ok = |v: &Imported| {
        let key = v.key.as_deref().map_or("none", |k| &k[..12]);
        format!("key={key} mime={} w={} h={}", v.mime, v.w, v.h)
    };
    blocking(app, "import", ctx, move |t| import(t, &name, &bytes), ok).await
}

/// 클립보드 첨부(명세 F5): 인자는 남은 자리 수·다음 그림 번호·그림 기본 이름의 언어(F14), 내용은 백엔드가 OS
/// 클립보드에서 읽는다.
#[tauri::command]
pub(crate) async fn assets_paste(
    app: AppHandle,
    remaining: i64,
    next_index: i64,
    language: String,
) -> Result<clipboard::Pasted, AppError> {
    let ctx = format!("remaining={remaining} next_index={next_index} language={language:?}");
    let paste = move |t: &TmpAssets| {
        clipboard::paste(t, clipboard::read_os, remaining, next_index, &language)
    };
    blocking(app, "paste", ctx, paste, clipboard::Pasted::summary).await
}

/// tmp 비우기(생성 화면 이탈).
#[tauri::command]
pub(crate) async fn assets_clear_tmp(app: AppHandle) -> Result<(), AppError> {
    let none = |_: &()| String::new();
    blocking(app, "clear_tmp", String::new(), TmpAssets::clear, none).await
}

/// tmp 첨부 중 keep 밖 키만 지우기(F19 — 시안 목록이 쓰는 첨부는 남김).
#[tauri::command]
pub(crate) async fn assets_retain_tmp(app: AppHandle, keep: Vec<String>) -> Result<(), AppError> {
    let ctx = format!("keep={}", keep.len());
    let ok = |n: &usize| format!("removed={n}");
    let retain = move |t: &TmpAssets| t.retain(&keep);
    blocking(app, "retain_tmp", ctx, retain, ok).await.map(drop)
}

/// 블로킹 스레드에서 실행하고 종단 한 줄(성공 INFO, 실패 `e.level()`·원인, baseline D6-1). 패닉 = E_IPC.
async fn blocking<T, F>(
    app: AppHandle,
    op: &'static str,
    ctx: String,
    f: F,
    ok: impl FnOnce(&T) -> String,
) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce(&TmpAssets) -> Result<T, AppError> + Send + 'static,
{
    let started = Instant::now();
    let result = tauri::async_runtime::spawn_blocking(move || f(&app.state::<TmpAssets>()))
        .await
        .unwrap_or_else(|e| {
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            let cmd = format!("assets_{op}");
            Err(AppError::new(ErrorCode::Ipc, &[("cmd", &cmd)])
                .with_cause(format!("task join failed panic={panic}")))
        });
    finish(op, &ctx, started, result, ok)
}

fn finish<T>(
    op: &str,
    ctx: &str,
    started: Instant,
    result: Result<T, AppError>,
    ok: impl FnOnce(&T) -> String,
) -> Result<T, AppError> {
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(v) => log::info!(target: "assets", "{op} result=ok {ctx} {} ms={ms}", ok(v)),
        Err(e) => {
            log::log!(target: "assets", e.level(), "{op} result=rejected {ctx} {} ms={ms}", e.for_log())
        }
    }
    result
}
