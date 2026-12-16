// export::folder: 출력 폴더 정하기(F9, s6-structure §3·§7) — 설정의 마지막 폴더 → 못 쓰면 기본 폴더(문서/popEditor, 문서 폴더가 없으면 홈/popEditor).
// 마지막 폴더가 있었는데 못 쓰게 됐으면 되돌림 표시(2026-12-16 사용자 확정). 폴더는 여기서 만들지 않는다(쓰는 쪽 몫). 경로는 로그에 싣지 않는다.
use std::path::{Path, PathBuf};

use serde::{Serialize, Serializer};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::error::{AppError, ErrorCode};
use crate::platform;
use crate::settings::SettingsStore;

/// 기본 폴더 이름(문서 폴더 아래).
const APP_DIR: &str = "popEditor";

/// 지금 출력 폴더. `reverted` = 저장된 마지막 폴더를 못 써 기본 폴더로 되돌림.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Folder {
    /// 화면 표시용 전체 경로(UTF-8 이 아닌 바이트는 대체 문자).
    #[serde(serialize_with = "lossy")]
    pub(super) path: PathBuf,
    pub(super) reverted: bool,
}

fn lossy<S: Serializer>(path: &Path, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&path.to_string_lossy())
}

/// 설정의 마지막 폴더 → 기본 폴더.
pub(super) fn current(app: &AppHandle) -> Result<Folder, AppError> {
    let paths = app.path();
    resolve(app.state::<SettingsStore>().get_last_dir(), || {
        default_dir(paths.document_dir().ok(), paths.home_dir().ok())
    })
}

/// OS 폴더 대화상자(메인 창 부모, 지금 폴더에서 시작 — 못 구하면 OS 기본 위치). 고르면 설정에 저장하고 그 뒤의 지금 폴더, 취소면 None.
pub(super) fn pick(app: &AppHandle) -> Result<Option<Folder>, AppError> {
    let mut dialog = app.dialog().file();
    match current(app) {
        Ok(start) => dialog = dialog.set_directory(start.path),
        Err(e) => log::warn!(target: "export", "dialog opens without start folder {}", e.for_log()),
    }
    if let Some(w) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&w);
    }
    let Some(picked) = dialog.blocking_pick_folder() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|_| {
        AppError::new(ErrorCode::Ipc, &[("cmd", "export_pick_folder")])
            .with_cause("dialog result not a file path")
    })?;
    check_picked(&path)?;
    app.state::<SettingsStore>().set_last_dir(&path)?;
    current(app).map(Some)
}

/// 고른 폴더가 이 컴퓨터의 절대 경로가 아니면(네트워크·장치 경로) 저장하지 않고 E_FORMAT.
pub(super) fn check_picked(path: &Path) -> Result<(), AppError> {
    if platform::is_local_absolute(path) {
        return Ok(());
    }
    let params = [
        ("field", "L_FIELD_EXPORT_FOLDER"),
        ("example", platform::LOCAL_DIR_EXAMPLE),
    ];
    Err(AppError::new(ErrorCode::Format, &params).with_cause("picked folder not a local path"))
}

/// 마지막 폴더가 쓸 수 있으면 그것, 아니면 `default()`. 저장된 값이 있었으면 되돌림.
pub(super) fn resolve(
    last: Option<PathBuf>,
    default: impl FnOnce() -> Result<PathBuf, AppError>,
) -> Result<Folder, AppError> {
    match last {
        Some(path) if usable(&path) => Ok(Folder {
            path,
            reverted: false,
        }),
        last => Ok(Folder {
            path: default()?,
            reverted: last.is_some(),
        }),
    }
}

/// 이 컴퓨터의 절대 경로(네트워크·장치 경로 아님)이고 있는 폴더.
fn usable(dir: &Path) -> bool {
    platform::is_local_absolute(dir) && dir.is_dir()
}

/// 문서 폴더(있는 폴더일 때만) 또는 홈 아래 `popEditor`. 둘 다 없으면 E_SAVE(사람 조치).
/// Linux 문서 폴더는 user-dirs 값이라 폴더가 없어도 경로가 온다(s6-precheck P0b).
pub(super) fn default_dir(
    documents: Option<PathBuf>,
    home: Option<PathBuf>,
) -> Result<PathBuf, AppError> {
    documents
        .filter(|d| d.is_dir())
        .or(home)
        .map(|d| d.join(APP_DIR))
        .ok_or_else(|| {
            AppError::new(ErrorCode::Save, &[("path", APP_DIR)])
                .with_cause("no documents or home folder")
        })
}

#[cfg(test)]
#[path = "folder_tests.rs"]
mod tests;
