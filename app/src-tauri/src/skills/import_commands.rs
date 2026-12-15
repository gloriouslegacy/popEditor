// skills::import_commands: 가져오기·내보내기 명령 skills_import_folder·zip·text·export(F15, s56-structure §1-2·§1-5).
// 대화상자는 Rust 쪽 dialog 플러그인으로만 연다(capabilities 에 권한이 없어 화면은 못 부름). 고른 경로·스킬 이름·본문은 로그·오류 params 에 싣지 않는다(F14).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use popeditor_core::limits;
use serde::Serialize;
use tauri::http::HeaderMap;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use super::builtin::{self, Builtin};
use super::commands::SkillRow;
use super::frontmatter::{join, read, write, Meta};
use super::import::{self, ImportOutcome, Imported};
use super::store::SkillStore;
use super::zip_io;
use crate::error::{text_in, AppError, ErrorCode, Lang};
use crate::storage;

const OVERWRITE_HEADER: &str = "x-overwrite";
const ZIP_FILE: &str = "zip";
const SKILL_FILE: &str = "SKILL.md";

/// 가져오기 응답. None = 대화상자 취소(null).
type Reply = Result<Option<ImportResult>, AppError>;

/// `exists` 면 `text` = 고쳐 받은 SKILL.md 전문 — 확인 뒤 `skills_import_text`(x-overwrite 1)로 다시 보낸다(무상태).
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportResult {
    status: &'static str,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    row: Option<SkillRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    skipped: usize,
    fixed: bool,
}

/// `file` = 고른 파일 이름(폴더 없이) — `I_SKILL_EXPORTED` 의 file.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct ExportResult {
    status: &'static str,
    file: String,
}

impl From<ImportOutcome> for ImportResult {
    fn from(o: ImportOutcome) -> Self {
        let (status, row, text) = match o.imported {
            Imported::Saved(s) => ("saved", Some(s.into()), None),
            Imported::Exists { text } => ("exists", None, Some(text)),
        };
        Self {
            status,
            name: o.name,
            row,
            text,
            skipped: o.skipped,
            fixed: o.fixed,
        }
    }
}

/// 폴더를 골라 가져온다. 취소면 null.
#[tauri::command]
pub(crate) async fn skills_import_folder(app: AppHandle, overwrite: bool) -> Reply {
    blocking(app, "import_folder", move |app| {
        let folder = picked(dialog(app).blocking_pick_folder())?;
        import_folder(&app.state(), folder, overwrite)
    })
    .await
}

/// `.zip` 파일을 골라 가져온다. 취소면 null.
#[tauri::command]
pub(crate) async fn skills_import_zip(app: AppHandle, overwrite: bool) -> Reply {
    blocking(app, "import_zip", move |app| {
        let file = picked(dialog(app).add_filter("zip", &["zip"]).blocking_pick_file())?;
        import_zip(&app.state(), file, overwrite)
    })
    .await
}

/// 붙여넣은 글 = raw 본문(UTF-8 바이트), 헤더 `x-overwrite: 0|1`. 같은 이름 확인 뒤 다시 보낼 때도 이것(null 없음).
#[tauri::command]
pub(crate) async fn skills_import_text(app: AppHandle, request: Request<'_>) -> Reply {
    let args = text_args(request.headers(), request.body());
    let f = move |app: &AppHandle| {
        let (bytes, overwrite) = args?;
        import::import_text(&app.state(), &bytes, overwrite).map(|o| Some(o.into()))
    };
    blocking(app, "import_text", f).await
}

/// zip(`<이름>/SKILL.md` 한 항목)을 만든 뒤 저장 위치를 고르게 해 원자적으로 쓴다. 기본 스킬도 된다(F15). 취소면 null.
#[tauri::command]
pub(crate) async fn skills_export(
    app: AppHandle,
    name: String,
    language: String,
) -> Result<Option<ExportResult>, AppError> {
    blocking(app, "export", move |app| {
        let lang = Lang::from_arg(&language)?;
        let pick = |file: &str| picked(dialog(app).set_file_name(file).blocking_save_file());
        export(&app.state(), &name, lang, pick)
    })
    .await
}

fn import_folder(s: &SkillStore, picked: Option<PathBuf>, overwrite: bool) -> Reply {
    let import = |p: PathBuf| import::import_folder(s, &p, overwrite).map(Into::into);
    picked.map(import).transpose()
}

fn import_zip(s: &SkillStore, picked: Option<PathBuf>, overwrite: bool) -> Reply {
    let import = |p: PathBuf| {
        let found = zip_io::read_zip(&read_zip_file(&p)?)?;
        import::import_zip(s, found, overwrite).map(Into::into)
    };
    picked.map(import).transpose()
}

/// 없는 스킬은 대화상자를 열기 전에 거부한다. 인자 이름은 찾기에만 쓰고, zip 안 이름·기본 파일 이름은
/// 저장된 이름(규칙 통과)만 쓴다.
fn export(
    s: &SkillStore,
    name: &str,
    lang: Lang,
    pick: impl FnOnce(&str) -> Result<Option<PathBuf>, AppError>,
) -> Result<Option<ExportResult>, AppError> {
    let (name, text) = match builtin::get(name) {
        Some(b) => (b.name.to_owned(), builtin_text(b, lang)?),
        None => s.file_text(name)?.ok_or_else(|| {
            AppError::new(ErrorCode::FileBroken, &[("file", SKILL_FILE)])
                .with_cause("export skill not found")
        })?,
    };
    let bytes = zip_io::write_zip(&name, text.as_bytes())?;
    let Some(path) = pick(&format!("{name}.zip"))? else {
        return Ok(None);
    };
    storage::write_atomic(&path, &bytes).map_err(|e| {
        AppError::new(ErrorCode::Save, &[("path", ZIP_FILE)])
            .with_cause(format_args!("export write kind={:?}", e.kind()))
    })?;
    let file = path.file_name().map(|f| f.to_string_lossy().into_owned());
    Ok(Some(ExportResult {
        status: "saved",
        file: file.unwrap_or_default(),
    }))
}

/// 기본 스킬 앞머리에 그 언어 제목·설명 글을 넣는다(F15 내보내기).
fn builtin_text(b: &Builtin, lang: Lang) -> Result<String, AppError> {
    let front_error = |e| ipc_error("skills_export").with_cause(format_args!("front {e:?}"));
    let meta = Meta {
        title: text_in(lang, b.title_key).to_owned(),
        description: text_in(lang, b.desc_key).to_owned(),
        ..read(&b.front).map_err(front_error)?
    };
    let front = write(&b.front, &meta).map_err(front_error)?;
    Ok(join(&front, b.body))
}

/// 고른 파일을 크기 먼저 보고 상한 + 1 바이트까지만 읽는다(넘으면 `read_zip` 이 다시 거부).
fn read_zip_file(file: &Path) -> Result<Vec<u8>, AppError> {
    let max = limits::get().skill_zip_max_bytes;
    let broken = |cause: &str| {
        AppError::new(ErrorCode::FileBroken, &[("file", ZIP_FILE)]).with_cause(cause.to_owned())
    };
    let stat = fs::metadata(file).map_err(|e| broken(&format!("stat kind={:?}", e.kind())))?;
    if !stat.is_file() {
        return Err(broken("zip not a regular file"));
    }
    if stat.len() > max as u64 {
        return Err(size_error(ZIP_FILE, max).with_cause("zip bytes"));
    }
    let mut bytes = Vec::new();
    fs::File::open(file)
        .and_then(|f| f.take(max as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| broken(&format!("read kind={:?}", e.kind())))?;
    Ok(bytes)
}

/// raw 본문 → (바이트, 덮어쓰기). 붙여넣기 상한을 복사 전에 본다. JSON 본문·이상한 헤더 값 = E_IPC.
fn text_args(headers: &HeaderMap, body: &InvokeBody) -> Result<(Vec<u8>, bool), AppError> {
    let max = limits::get().skill_paste_max_bytes;
    let overwrite = match headers.get(OVERWRITE_HEADER).map(|v| v.as_bytes()) {
        None | Some(b"0") => false,
        Some(b"1") => true,
        Some(_) => return Err(ipc_error("skills_import_text").with_cause("bad overwrite header")),
    };
    match body {
        InvokeBody::Raw(bytes) if bytes.len() > max => {
            Err(size_error(SKILL_FILE, max).with_cause(format_args!("paste bytes={}", bytes.len())))
        }
        InvokeBody::Raw(bytes) => Ok((bytes.clone(), overwrite)),
        InvokeBody::Json(_) => Err(ipc_error("skills_import_text").with_cause("body not raw")),
    }
}

/// 메인 창을 부모로 둔 파일 창(열린 동안 앱 창 입력을 막아 다시 누르기 방지). 창이 없으면 부모 없이.
fn dialog(app: &AppHandle) -> FileDialogBuilder<tauri::Wry> {
    let builder = app.dialog().file();
    match app.get_webview_window("main") {
        Some(w) => builder.set_parent(&w),
        None => builder,
    }
}

/// 데스크톱 대화상자는 늘 파일 경로를 돌려준다. URL 꼴이면 경로를 싣지 않고 E_IPC.
fn picked(path: Option<FilePath>) -> Result<Option<PathBuf>, AppError> {
    path.map(|p| p.into_path())
        .transpose()
        .map_err(|_| ipc_error("skills_dialog").with_cause("dialog result not a file path"))
}

fn ipc_error(cmd: &str) -> AppError {
    AppError::new(ErrorCode::Ipc, &[("cmd", cmd)])
}

fn size_error(file: &str, max: usize) -> AppError {
    let limit = (max as f64 / 1_048_576.0).to_string();
    AppError::new(ErrorCode::FileSize, &[("file", file), ("limit", &limit)])
}

/// 블로킹 스레드에서 실행하고 종단 한 줄(INFO, 실패는 `e.level()`·원인, baseline D6-1). 취소는 `result=cancelled`. 패닉 = E_IPC.
async fn blocking<T, F>(app: AppHandle, op: &'static str, f: F) -> Result<Option<T>, AppError>
where
    T: Send + 'static,
    F: FnOnce(&AppHandle) -> Result<Option<T>, AppError> + Send + 'static,
{
    let started = Instant::now();
    let result = tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .unwrap_or_else(|e| {
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            Err(ipc_error(&format!("skills_{op}"))
                .with_cause(format!("task join failed panic={panic}")))
        });
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(Some(_)) => log::info!(target: "skills", "{op} result=ok ms={ms}"),
        Ok(None) => log::info!(target: "skills", "{op} result=cancelled ms={ms}"),
        Err(e) => {
            log::log!(target: "skills", e.level(), "{op} result=rejected {} ms={ms}", e.for_log())
        }
    }
    result
}

#[cfg(test)]
#[path = "import_commands_tests.rs"]
mod tests;
