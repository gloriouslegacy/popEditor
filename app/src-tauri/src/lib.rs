// boot: 플러그인·setup·명령 등록 조립(baseline D3). 플러그인 순서: single-instance → log → updater(D6).
// shortcut: update 오류 코드가 아직 쓰이지 않아 비테스트 빌드에서 dead_code, update(D6)가 쓰기 시작하면 이 allow 를 지운다.
#[cfg_attr(not(test), allow(dead_code))]
mod error;
mod logging;
mod platform;
mod redact;
mod storage;

use tauri::{AppHandle, Manager};

/// 데이터 폴더를 쓸 수 없을 때의 종료 코드(release R8).
const EXIT_DATA_DIR: i32 = 1;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_main_window(app)
        }))
        .plugin(logging::plugin())
        .setup(|app| {
            log::info!("boot start version={}", app.package_info().version);
            // D9 에서 추가 예정: 스모크 모드면 데이터 폴더 덮어쓰기 값을 storage 에 넘기고 실패 시 표식 후 종료 코드 2.
            if let Err(err) = storage::init(app.handle()) {
                log::error!("boot abort exit={EXIT_DATA_DIR} err={err}");
                log::logger().flush();
                platform::fatal_dialog(&err.to_string());
                std::process::exit(EXIT_DATA_DIR);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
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
