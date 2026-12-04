// platform: OS 차이(baseline D3·D4). OS 분기(`#[cfg]`)는 이 모듈 안에만 둔다.

/// 치명 오류를 OS 기본 메시지 상자로 보여 주고 닫힐 때까지 기다린다. `message` 는 `코드: 문구` 형태.
#[cfg(windows)]
pub(crate) fn fatal_dialog(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, caption) = (wide(message), wide("popEditor"));
    // SAFETY: 두 버퍼는 NUL 로 끝나는 UTF-16 이고 호출이 끝날 때까지 살아 있다. 소유 창 없음(null).
    let pressed = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
    if pressed == 0 {
        log::warn!(target: "platform", "fatal dialog not shown err={}", std::io::Error::last_os_error());
    }
}

/// Windows 외 OS(V5 전까지 개발용): 기본 대화상자 수단을 두지 않고 로그만 남긴다.
#[cfg(not(windows))]
pub(crate) fn fatal_dialog(message: &str) {
    log::warn!(target: "platform", "fatal dialog unsupported on this OS, logged only message={message}");
}
