// boot: 플러그인·setup·명령 등록 조립(baseline D3). 플러그인 순서: single-instance → log → updater(D6).
mod ai;
mod assets;
mod error;
mod fonts;
mod jobs;
mod logging;
mod platform;
mod presets;
mod projects;
mod redact;
mod settings;
mod skills;
mod smoke;
mod storage;
mod templates;
mod update;

use std::borrow::Cow;
use std::path::PathBuf;

/// 숨은 PDF 그리기 모드(render.md R6). `main` 이 single-instance·Tauri 보다 먼저 부른다.
pub use assets::pdf_child_main;

use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, WebviewWindowBuilder};

use error::{AppError, ErrorCode};
use smoke::Smoke;
use update::UpdateState;

/// 데이터 폴더를 쓸 수 없을 때의 종료 코드(release R8). 스모크 모드는 대화상자 없이 2.
const EXIT_DATA_DIR: i32 = 1;
const EXIT_SMOKE_DATA_DIR: i32 = 2;

/// setup 이 정한 데이터 폴더(popasset 해석용 상태).
struct DataDir(PathBuf);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_main_window(app);
            smoke::on_second_instance(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("popasset", |ctx, req| popasset(ctx.app_handle(), &req))
        .invoke_handler(commands())
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // 두 정리의 대기 시간이 더해지지 않게 함께 돌린다.
                std::thread::scope(|s| {
                    s.spawn(|| {
                        if let Some(logins) = app.try_state::<settings::Logins>() {
                            logins.close();
                        }
                    });
                    if let Some(usage) = app.try_state::<ai::usage::UsageCache>() {
                        usage.cancel_all();
                    }
                });
                if let Some(tmp) = app.try_state::<assets::TmpAssets>() {
                    clear_tmp(&tmp, "exit");
                }
            }
        });
}

fn commands() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        app_version,
        assets::assets_import,
        assets::assets_paste,
        assets::assets_clear_tmp,
        fonts::fonts_list,
        fonts::fonts_upload,
        fonts::fonts_delete,
        fonts::fonts_layout,
        jobs::jobs_generate,
        jobs::jobs_edit,
        jobs::jobs_cancel,
        presets::presets_list,
        presets::presets_get,
        presets::presets_save,
        presets::presets_duplicate,
        presets::presets_delete,
        presets::presets_validate,
        presets::presets_add_logo,
        projects::projects_create,
        projects::projects_save_design,
        projects::projects_rename,
        projects::projects_reapply,
        projects::projects_list,
        projects::projects_open,
        projects::projects_delete,
        projects::projects_history,
        projects::projects_record_edit,
        projects::projects_undo,
        settings::settings_get,
        settings::settings_recheck,
        settings::settings_set_order,
        settings::settings_set_enabled,
        settings::settings_set_model,
        settings::settings_refresh_models,
        settings::settings_set_usage,
        settings::settings_set_general,
        settings::settings_usage,
        settings::settings_save_key,
        settings::settings_delete_key,
        settings::settings_unlock_keys,
        settings::settings_login,
        settings::settings_login_cancel,
        settings::settings_login_code,
        settings::settings_logout,
        settings::settings_open_link,
        skills::skills_list,
        skills::skills_get,
        skills::skills_save,
        skills::skills_delete,
        skills::skills_set_enabled,
        skills::skills_import_folder,
        skills::skills_import_zip,
        skills::skills_import_text,
        skills::skills_import_link,
        skills::skills_export,
        smoke::smoke_ready,
        templates::templates_list,
        templates::templates_save,
        templates::templates_delete,
        update::update_check,
        update::update_install
    ]
}

/// boot setup: log → limits 검사 → updater → 데이터 폴더 → 상태 manage → 정리 → 백그라운드 → 메인 창.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // 로그 폴더 실패도 E_DATA_DIR 로 끝내려고 log 를 여기서 붙인다(updater 는 순서를 지키려고 그 뒤).
    let log_ready = app.handle().plugin(logging::plugin());
    log::info!("boot start version={}", app.package_info().version);
    app.manage(Smoke::from_env(smoke_auto_update));
    let smoke = app.state::<Option<Smoke>>();
    let smoke = smoke.as_ref();
    log_ready.unwrap_or_else(|e| abort_data_dir(&log_dir_error(app.handle(), &e), smoke));
    // 내장 limits.json 이 core Limits 와 맞는지 한 번(이후 limits::get() 이 패닉하지 않음). 정상 빌드는 core 테스트가 보장.
    if let Err(e) = popeditor_core::limits::check_all() {
        log::error!("boot abort limits check failed err={e}");
        return Err(e.into());
    }
    app.handle()
        .plugin(tauri_plugin_updater::Builder::new().build())?;
    app.manage(UpdateState::new(smoke.and_then(Smoke::update_url_override)));
    let dir = storage::init(app.handle(), smoke.and_then(Smoke::data_dir_override))
        .unwrap_or_else(|err| abort_data_dir(&err, smoke));
    if let Some(s) = smoke {
        s.data_dir_ready(&dir);
    }
    app.manage(fonts::FontStore::new(&dir));
    app.manage(presets::PresetStore::new(&dir));
    app.manage(templates::TemplateStore::new(&dir));
    app.manage(settings::SettingsStore::load(&dir));
    app.manage(skills::SkillStore::new(&dir));
    app.manage(settings::Logins::default());
    app.manage(ai::StatusCache::new());
    app.manage(ai::usage::UsageCache::new());
    app.manage(jobs::JobStore::new());
    let projects = projects::ProjectStore::new(&dir);
    // 끝나지 못한 생성의 `.new-*` 폴더 정리. 실패해도 시작은 계속(목록은 그 폴더를 무시).
    if let Err(e) = projects.clean_staging() {
        log::warn!("projects staging cleanup failed {}", e.for_log());
    }
    app.manage(projects);
    let tmp = assets::TmpAssets::new(&dir);
    clear_tmp(&tmp, "start");
    app.manage(tmp);
    presets::cleanup_logos(&app.state::<presets::PresetStore>());
    let handle = app.handle().clone();
    // 키 준비(잠긴 키가 있으면 잠금 해제 창, redact 등록)·첫 AI 상태 확인은 시작을 막지 않는다
    // (그동안 배지 확인 중, settings_get 은 끝날 때까지 기다림).
    tauri::async_runtime::spawn_blocking(move || {
        ai::keys::start_once();
        handle.state::<ai::StatusCache>().refresh();
    });
    app.manage(DataDir(dir));
    // 설정의 창은 `create: false`: tauri 가 setup 전에 만들면 막힌 폴더에서 패닉하고, 치명 대화상자 뒤에 빈 창이 보인다.
    let main = &app.config().app.windows[0];
    let theme = app.state::<settings::SettingsStore>().get().general.theme;
    WebviewWindowBuilder::from_config(app.handle(), main)?
        .theme(settings::window_theme(theme))
        .build()?;
    Ok(())
}

/// 첨부 tmp 비우기(시작·종료, 명세 F5). 실패해도 시작·종료는 계속한다(남은 파일은 다음 비우기 때).
fn clear_tmp(tmp: &assets::TmpAssets, at: &str) {
    if let Err(e) = tmp.clear() {
        log::warn!("tmp cleanup failed at={at} {}", e.for_log());
    }
}

/// 로그 폴더를 쓸 수 없음 = E_DATA_DIR(F1 예외). 로거가 없어 기록은 남지 않고 대화상자·표식만 나간다.
fn log_dir_error(app: &AppHandle, err: &tauri::Error) -> AppError {
    let path = app.path().app_log_dir().map_or_else(
        |_| app.config().identifier.clone(),
        |dir| dir.display().to_string(),
    );
    AppError::new(ErrorCode::DataDir, &[("path", &path)])
        .with_cause(format_args!("log init err={err}"))
}

/// 데이터 폴더 실패 종료. 일반 모드는 대화상자 + 1, 스모크 모드는 표식(E_DATA_DIR) + 2(R8).
fn abort_data_dir(err: &AppError, smoke: Option<&Smoke>) -> ! {
    let code = smoke.map_or(EXIT_DATA_DIR, |_| EXIT_SMOKE_DATA_DIR);
    log::error!("boot abort exit={code} {}", err.for_log());
    if let Some(s) = smoke {
        s.data_dir_failed();
    }
    log::logger().flush();
    if smoke.is_none() {
        let lang = error::Lang::from_tag(&platform::os_language_tag());
        let text = err.message_in(lang);
        platform::fatal_dialog(&format!("{}: {text}", ErrorCode::DataDir.as_str()));
    }
    std::process::exit(code);
}

/// 스모크 AUTO_UPDATE: smoke 가 부르고 boot 가 update 설치로 잇는다(smoke·update 는 서로 모름).
fn smoke_auto_update(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let smoke = app.state::<Option<Smoke>>();
        let smoke = smoke
            .as_ref()
            .expect("auto update is wired only in smoke mode");
        let updates = app.state::<UpdateState>();
        if let Err(code) = update::install(&app, &updates, || smoke.update_installing()).await {
            smoke.update_failed(&app, code);
        }
    });
}

/// `popasset://` 요청(design-format F4). builtin-fonts 는 fonts, 그 밖 영역은 storage 가 데이터 폴더 안으로 해석.
/// 형식 밖·영역에 안 맞는 확장자·없는 파일은 본문 없는 404. 로그는 영역·키 앞 12자·상태만.
fn popasset(app: &AppHandle, req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let (area, rest) = storage::split_uri(req.uri()).unwrap_or_default();
    let body = if area == "builtin-fonts" {
        fonts::builtin_file(rest)
            .filter(|_| storage::allowed_ext(area, rest))
            .map(Cow::Borrowed)
            .ok_or(StatusCode::NOT_FOUND)
    } else {
        match app.try_state::<DataDir>() {
            Some(dir) => storage::resolve(&dir.0, area, rest)
                .ok_or(StatusCode::NOT_FOUND)
                .and_then(|path| storage::read_asset(&path)),
            None => Err(StatusCode::SERVICE_UNAVAILABLE),
        }
    };
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok());
    let response = storage::asset_response(rest, origin, body);
    let name = rest.rsplit_once('/').map_or(rest, |(_, name)| name);
    let key: String = name.chars().take(12).collect();
    let area: String = area.chars().take(12).collect();
    // 503(데이터 폴더 상태 없음)은 이 줄이 유일한 기록이라 WARN. 500 은 storage 가 원인과 함께 WARN 을 남겼다(D6-1).
    let level = if response.status() == StatusCode::SERVICE_UNAVAILABLE {
        log::Level::Warn
    } else {
        log::Level::Debug
    };
    let status = response.status().as_u16();
    log::log!(
        level,
        "popasset request area={area} key={key} status={status}"
    );
    response
}

/// 앱 버전 = Cargo 패키지 버전(R6 버전 원천).
#[tauri::command]
fn app_version() -> Result<String, AppError> {
    Ok(env!("CARGO_PKG_VERSION").to_owned())
}

/// 두 번째 실행이 들어오면 기존 main 창을 앞으로 가져온다(R5). 두 번째 프로세스는 플러그인이 종료시킨다.
fn focus_main_window(app: &AppHandle) {
    log::info!("second instance, focusing main window");
    let Some(window) = app.get_webview_window("main") else {
        log::warn!("second instance: main window missing");
        return;
    };
    let shown = window
        .unminimize()
        .and_then(|()| window.show())
        .and_then(|()| window.set_focus());
    if let Err(e) = shown {
        log::warn!("second instance: focus main window failed err={e}");
    }
}
