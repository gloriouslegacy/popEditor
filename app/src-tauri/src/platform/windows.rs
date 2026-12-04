// platform(Windows): mod.rs 가 `#[cfg(windows)]` 로 고르는 구현. 시그니처·설명은 mod.rs.

use std::ffi::OsString;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// 프로세스 생성 플래그 CREATE_NO_WINDOW(콘솔 창을 띄우지 않음). windows-sys 기능 추가 대신 값만 둔다.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(super) fn fatal_dialog(message: &str) {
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

pub(super) fn exe_names(cmd: &str) -> Vec<OsString> {
    ["exe", "cmd", "bat"]
        .iter()
        .map(|ext| format!("{cmd}.{ext}").into())
        .collect()
}

pub(super) fn known_bin_dirs() -> Vec<PathBuf> {
    [
        ("LOCALAPPDATA", r"agy\bin"),
        ("APPDATA", "npm"),
        ("USERPROFILE", r".local\bin"),
        ("LOCALAPPDATA", r"Programs\OpenAI\Codex\bin"),
    ]
    .iter()
    .filter_map(|(var, rel)| std::env::var_os(var).map(|base| PathBuf::from(base).join(rel)))
    .collect()
}

pub(super) fn prepare_child(cmd: &mut Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
}

pub(super) fn kill_tree(child: &mut Child) -> std::io::Result<()> {
    let pid = child.id();
    let tree = Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match tree {
        Ok(s) if s.success() => log::debug!(target: "platform", "process tree killed pid={pid}"),
        other => {
            log::warn!(target: "platform", "taskkill tree failed pid={pid} result={other:?}, killing child only");
            child.kill()?;
        }
    }
    child.wait().map(drop)
}

#[cfg(test)]
pub(super) fn write_fake_cli(dir: &std::path::Path, name: &str, script_body: &str) -> PathBuf {
    let path = dir.join(format!("{name}.cmd"));
    std::fs::write(&path, format!("@echo off\r\n{script_body}\r\n")).expect("write fake cli");
    path
}
