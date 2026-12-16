// export: 출력(F9) 명령 경계 — 준비 정보·출력 폴더 고르기·폴더 열기·내보내기(s6-structure §3). 폴더는 화면이 경로로 넘기지 않고
// 대화상자·설정·기본 폴더로만 정한다(§7). 명령은 async + spawn_blocking, 종단 로그 한 줄(D6-1). 폴더 경로는 로그에 싣지 않는다.
mod exporter;
mod folder;
mod inputs;
mod print;
mod run;

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use popeditor_core::{design_warnings, DesignWarning, OutputFormat};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use self::folder::Folder;
use self::print::PrintImage;
use self::run::Request;
use crate::assets::TmpAssets;
use crate::error::{AppError, ErrorCode};
use crate::platform;
use crate::projects::{read, ProjectStore};

/// 출력 화면 처음 값. `formats`·`dpi` 는 프리셋 값(이번 출력 기본), `jpgQuality` 는 limits 기본.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportPrep {
    name: String,
    w: u32,
    h: u32,
    formats: Vec<OutputFormat>,
    dpi: u32,
    jpg_quality: u8,
    folder: Folder,
    warnings: Vec<DesignWarning>,
}

/// export_run·인쇄 그림은 앱 전체에서 한 번에 하나 — 뒤에 온 호출은 블로킹 스레드에서 앞 것이 끝날 때까지 기다린다
/// (같은 폴더·같은 번호를 두고 다투지 않고, 큰 출력 여러 개가 메모리를 동시에 잡지 않게).
static RUN_TURN: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    RUN_TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 내보내기 결과. 실패한 형식이 있어도 이미 쓴 파일은 `files` 에 남는다(F9 쓰기 실패 → 만든 파일 목록).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportDone {
    files: Vec<SavedFile>,
    failures: Vec<Failure>,
    design_warnings: Vec<DesignWarning>,
    warnings: Vec<Notice>,
}

#[derive(Debug, Serialize)]
struct SavedFile {
    name: String,
    bytes: u64,
}

#[derive(Debug, Serialize)]
struct Failure {
    format: OutputFormat,
    error: AppError,
}

/// 경고 하나: 문구 키 + 자리표시 값.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Notice {
    code: &'static str,
    params: BTreeMap<&'static str, String>,
}

impl ExportDone {
    /// 측정 줄 조각(경로·파일 이름 없음).
    fn summary(&self) -> String {
        let bytes: u64 = self.files.iter().map(|f| f.bytes).sum();
        let (files, failed) = (self.files.len(), self.failures.len());
        format!("files={files} failed={failed} bytes={bytes}")
    }
}

/// 저장된 시안으로 출력 준비 정보. 없는 id·형식 밖 id = null, 손상 = E_FILE_BROKEN(projects 규칙).
#[tauri::command]
pub(crate) async fn export_prepare(
    app: AppHandle,
    project_id: String,
) -> Result<Option<ExportPrep>, AppError> {
    let ctx = format!("id={:?}", project_id.chars().take(6).collect::<String>());
    let run = move |app: &AppHandle| prepare(&app.state(), &project_id, folder::current(app)?);
    blocking(app, "prepare", run, move |p| match p {
        Some(p) => format!("{ctx} found=true reverted={}", p.folder.reverted),
        None => format!("{ctx} found=false"),
    })
    .await
}

/// OS 폴더 대화상자로 출력 폴더를 고르고 설정에 저장한다. 취소면 null.
#[tauri::command]
pub(crate) async fn export_pick_folder(app: AppHandle) -> Result<Option<Folder>, AppError> {
    blocking(app, "pick_folder", folder::pick, |f| match f {
        Some(f) => format!("picked=true reverted={}", f.reverted),
        None => "picked=false".to_owned(),
    })
    .await
}

/// 지금 출력 폴더를 OS 파일 관리자로 연다(경로 인자 없음). 열지 못하면 WARN 한 줄, 화면 오류 없음(§3).
#[tauri::command]
pub(crate) async fn export_open_folder(app: AppHandle) -> Result<(), AppError> {
    let run = |app: &AppHandle| {
        let dir = folder::current(app)?.path;
        Ok(platform::open_folder(&dir)
            .inspect_err(
                |e| log::warn!(target: "export", "open folder failed kind={:?} {e}", e.kind()),
            )
            .is_ok())
    };
    blocking(app, "open_folder", run, |opened| format!("opened={opened}"))
        .await
        .map(drop)
}

/// 지금 출력 폴더(없으면 만듦)에 고른 형식으로 새 파일을 쓴다. 없는 id = null. 종단 줄이 측정 줄(형식·파일 수·바이트·ms).
#[tauri::command]
pub(crate) async fn export_run(
    app: AppHandle,
    project_id: String,
    formats: Vec<OutputFormat>,
    dpi: u32,
    jpg_quality: u32,
) -> Result<Option<ExportDone>, AppError> {
    let n = formats.len();
    let req = Request {
        project_id,
        formats,
        dpi,
        jpg_quality,
    };
    let work = move |app: &AppHandle| {
        let _turn = turn();
        let dir = folder::current(app)?.path;
        let today = chrono::Local::now().format("%Y%m%d").to_string();
        run::run(&app.state(), &app.state(), &dir, &req, &today)
    };
    blocking(app, "run", work, move |done| match done {
        Some(d) => format!("formats={n} {}", d.summary()),
        None => format!("formats={n} found=false"),
    })
    .await
}

/// 인쇄 그림: 저장된 시안을 PNG 로 tmp 에 쓰고 키(`popasset://tmp/<key>`)와 실제 크기 mm. 없는 id = null.
/// 인쇄 창은 화면이 `window.print()` 로 연다(s6-precheck P0a).
#[tauri::command]
pub(crate) async fn export_print_image(
    app: AppHandle,
    project_id: String,
) -> Result<Option<PrintImage>, AppError> {
    let ctx = format!("id={:?}", project_id.chars().take(6).collect::<String>());
    let work = move |app: &AppHandle| {
        let data = app.state::<crate::DataDir>();
        let attachments = app.state::<TmpAssets>();
        let attached = |key: &str| attachments.get(key).is_some();
        print::image(&app.state(), &app.state(), &data.0, &project_id, &attached)
    };
    blocking(app, "print_image", work, move |p| match p {
        Some(p) => format!("{ctx} found=true key={}", &p.key[..12]),
        None => format!("{ctx} found=false"),
    })
    .await
}

fn prepare(store: &ProjectStore, id: &str, folder: Folder) -> Result<Option<ExportPrep>, AppError> {
    let Some(opened) = read::open_for_export(store, id)? else {
        return Ok(None);
    };
    let (meta, design) = (opened.meta, opened.design);
    Ok(Some(ExportPrep {
        warnings: design_warnings(&design, &meta.preset),
        name: meta.name,
        w: design.canvas.w,
        h: design.canvas.h,
        formats: meta.preset.outputs,
        dpi: meta.preset.dpi,
        jpg_quality: popeditor_core::limits::get().jpg_quality_default,
        folder,
    }))
}

/// 블로킹 스레드에서 실행하고 종단 한 줄: 성공 INFO, 실패 `e.level()`·코드·원인(D6-1, params 의 폴더·파일 이름은 싣지 않음). 패닉 = E_IPC.
async fn blocking<T, F>(
    app: AppHandle,
    op: &'static str,
    f: F,
    ok: impl FnOnce(&T) -> String,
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
            let cmd = format!("export_{op}");
            Err(AppError::new(ErrorCode::Ipc, &[("cmd", &cmd)])
                .with_cause(format!("task join failed panic={panic}")))
        });
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(v) => log::info!(target: "export", "{op} result=ok {} ms={ms}", ok(v)),
        Err(e) => {
            log::log!(target: "export", e.level(), "{op} result=rejected {} ms={ms}", e.for_log_code())
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::future::Future;
    use std::path::PathBuf;

    use popeditor_core::{Design, ProjectMeta};

    use super::*;

    const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
    const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");

    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            if let Err(e) = fs::remove_dir_all(&self.0) {
                eprintln!("test dir cleanup failed {}: {e}", self.0.display());
            }
        }
    }

    fn store(name: &str) -> (TempDir, ProjectStore) {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-export-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        let store = ProjectStore::new(&dir);
        (TempDir(dir), store)
    }

    fn folder() -> Folder {
        Folder {
            path: PathBuf::from("/docs/popEditor"),
            reverted: true,
        }
    }

    #[test]
    fn prepare_returns_preset_defaults_folder_and_warnings() {
        let (_tmp, store) = store("prepare");
        let meta: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
        let design: Design = serde_json::from_str(DESIGN).unwrap();
        let name = meta.name.clone();
        let id = store.create(meta, &design, &[], &[]).unwrap().id;
        let prep = prepare(&store, &id, folder()).unwrap().expect("found");
        let json = serde_json::to_value(&prep).unwrap();
        let quality = popeditor_core::limits::get().jpg_quality_default;
        let want = serde_json::json!({
            "name": name, "w": 1080, "h": 1920, "formats": ["png"], "dpi": 72,
            "jpgQuality": quality, "folder": {"path": "/docs/popEditor", "reverted": true},
            "warnings": [{"kind": "safeMargin", "id": "c0ffee01"}],
        });
        assert_eq!(json, want);
    }

    #[test]
    fn prepare_missing_or_bad_project_is_none() {
        let (_tmp, store) = store("missing");
        assert!(prepare(&store, "ffffffffffffffff", folder())
            .unwrap()
            .is_none());
        assert!(prepare(&store, "../x", folder()).unwrap().is_none());
    }

    /// 폴더 열기 명령은 AppHandle 하나만 받는다 — 화면이 경로를 넘길 인자가 없다(§7).
    #[test]
    fn open_folder_takes_no_path_argument() {
        fn app_only<F: Future>(_: fn(AppHandle) -> F) {}
        app_only(export_open_folder);
        app_only(export_pick_folder);
    }
}
