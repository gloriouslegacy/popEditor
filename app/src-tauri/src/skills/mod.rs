// skills: 스킬(F15) 저장·가져오기·내보내기·요청에 넣을 스킬 고르기(s56-structure §1).
use std::time::Instant;

use log::Level;
use tauri::AppHandle;

use crate::error::{AppError, ErrorCode};

mod builtin;
mod commands;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장·가져오기(F15)가 부른다")
)]
mod frontmatter;
mod import;
mod import_commands;
mod import_link;
mod link;
mod rules;
mod select;
mod store;
mod zip_io;

pub(crate) use commands::*; // skills_list·get·save·delete·set_enabled(+ tauri 명령 매크로)
pub(crate) use import_commands::*; // skills_import_folder·zip·text·export(+ tauri 명령 매크로)
pub(crate) use import_link::*; // skills_import_link(+ tauri 명령 매크로)
pub(crate) use select::{for_request, Picked, Place};
pub(crate) use store::SkillStore;

/// 기본 스킬 수(jobs 칩 개수 사전 상한).
pub(crate) const BUILTIN_COUNT: usize = builtin::BUILTIN_NAMES.len();

const MIB: usize = 1 << 20;

/// 크기 상한 초과. 1MiB 미만 상한은 소수 MB 대신 E_FILE_SIZE_KIB 정수 KiB(2026-12-16 사용자 확정), 그 밖은 E_FILE_SIZE(MB).
fn size_error(file: &str, max: usize) -> AppError {
    let (code, limit) = if max < MIB {
        (ErrorCode::FileSizeKib, (max >> 10).to_string())
    } else {
        (ErrorCode::FileSize, (max as f64 / MIB as f64).to_string())
    };
    AppError::new(code, &[("file", file), ("limit", &limit)])
}

/// 블로킹 스레드에서 실행하고 종단 한 줄(baseline D6-1): 성공은 `level` 로 `result=ok`(`cancelled(값)` 이면
/// 대화상자 취소 `result=cancelled`), 실패는 `e.level()`·원인. join 패닉 = E_IPC `skills_<op>`.
async fn blocking<T, F>(
    app: AppHandle,
    op: &'static str,
    level: Level,
    cancelled: fn(&T) -> bool,
    f: F,
) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce(&AppHandle) -> Result<T, AppError> + Send + 'static,
{
    let started = Instant::now();
    let result = tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .unwrap_or_else(|e| {
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            let cmd = format!("skills_{op}");
            Err(AppError::new(ErrorCode::Ipc, &[("cmd", &cmd)])
                .with_cause(format!("task join failed panic={panic}")))
        });
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(v) => {
            let word = if cancelled(v) { "cancelled" } else { "ok" };
            log::log!(target: "skills", level, "{op} result={word} ms={ms}")
        }
        Err(e) => {
            log::log!(target: "skills", e.level(), "{op} result=rejected {} ms={ms}", e.for_log())
        }
    }
    result
}
