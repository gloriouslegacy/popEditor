// boot: 플러그인·setup·명령 등록 조립(baseline D3). 플러그인 순서: single-instance → log → updater(D6).
mod error;
mod fonts;
mod logging;
mod platform;
mod redact;
mod smoke;
mod storage;
mod update;

use tauri::{AppHandle, Manager};

use error::AppError;
use smoke::Smoke;
use update::UpdateState;

/// 데이터 폴더를 쓸 수 없을 때의 종료 코드(release R8). 스모크 모드는 대화상자 없이 2.
const EXIT_DATA_DIR: i32 = 1;
const EXIT_SMOKE_DATA_DIR: i32 = 2;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_main_window(app);
            smoke::on_second_instance(app);
        }))
        .plugin(logging::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            app_version,
            fonts::fonts_list,
            smoke::smoke_ready,
            update::update_check,
            update::update_install
        ])
        .setup(|app| {
            log::info!("boot start version={}", app.package_info().version);
            app.manage(Smoke::from_env(smoke_auto_update));
            let smoke = app.state::<Option<Smoke>>();
            let smoke = smoke.as_ref();
            app.manage(UpdateState::new(smoke.and_then(Smoke::update_url_override)));
            let dir = storage::init(app.handle(), smoke.and_then(Smoke::data_dir_override))
                .unwrap_or_else(|err| abort_data_dir(&err, smoke));
            if let Some(s) = smoke {
                s.data_dir_ready(&dir);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// 데이터 폴더 실패 종료. 일반 모드는 대화상자 + 1, 스모크 모드는 표식(E_DATA_DIR) + 2(R8).
fn abort_data_dir(err: &AppError, smoke: Option<&Smoke>) -> ! {
    let code = smoke.map_or(EXIT_DATA_DIR, |_| EXIT_SMOKE_DATA_DIR);
    log::error!("boot abort exit={code} err={err}");
    if let Some(s) = smoke {
        s.data_dir_failed();
    }
    log::logger().flush();
    if smoke.is_none() {
        platform::fatal_dialog(&err.to_string());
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
