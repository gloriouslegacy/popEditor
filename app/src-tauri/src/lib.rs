// boot: 플러그인·setup·명령 등록 조립(baseline D3). 플러그인은 D4~D6 에서 추가.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
