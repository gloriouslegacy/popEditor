// boot: 플러그인·setup·명령 등록 조립(baseline D3). 플러그인은 D4~D6 에서 추가.
// shortcut: 아직 호출하는 모듈이 없어 비테스트 빌드에서 dead_code, logging(D5)·update 가 쓰기 시작하면 이 allow 를 지운다.
#[cfg_attr(not(test), allow(dead_code))]
mod error;
#[cfg_attr(not(test), allow(dead_code))]
mod redact;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
