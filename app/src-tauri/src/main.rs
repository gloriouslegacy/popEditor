// 릴리스 빌드에서 Windows 콘솔 창을 띄우지 않는다.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 숨은 PDF 그리기 모드(render.md R6)는 single-instance·Tauri·로그보다 먼저 갈라져 끝난다.
    if let Some(code) = popeditor_lib::pdf_child_main() {
        std::process::exit(code);
    }
    popeditor_lib::run()
}
