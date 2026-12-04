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
    bin_dirs_from(|var| std::env::var_os(var))
}

/// 환경변수 값이 비었거나 상대 경로인 항목은(작업 폴더 기준 탐색이 되므로) 뺀다.
fn bin_dirs_from(env: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    [
        ("LOCALAPPDATA", r"agy\bin"),
        ("APPDATA", "npm"),
        ("USERPROFILE", r".local\bin"),
        ("LOCALAPPDATA", r"Programs\OpenAI\Codex\bin"),
    ]
    .iter()
    .filter_map(|(var, rel)| {
        let base = PathBuf::from(env(var)?);
        base.is_absolute().then(|| base.join(rel))
    })
    .collect()
}

pub(super) fn prepare_child(cmd: &mut Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
}

/// PATH 조작을 피하려고 `%SystemRoot%\System32\taskkill.exe` 를 쓴다(SystemRoot 가 없거나 상대면 이름 그대로).
fn taskkill_program(system_root: Option<OsString>) -> PathBuf {
    match system_root.map(PathBuf::from) {
        Some(root) if root.is_absolute() => root.join(r"System32\taskkill.exe"),
        _ => PathBuf::from("taskkill"),
    }
}

pub(super) fn kill_tree(child: &mut Child) -> std::io::Result<()> {
    let pid = child.id();
    let tree = Command::new(taskkill_program(std::env::var_os("SystemRoot")))
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match tree {
        Ok(s) if s.success() => log::debug!(target: "platform", "process tree killed pid={pid}"),
        other => {
            log::warn!(target: "platform", "taskkill tree failed pid={pid} result={other:?}, killing child only, grandchild processes may remain");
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

#[cfg(test)]
mod tests {
    use super::{bin_dirs_from, taskkill_program};
    use std::path::PathBuf;

    #[test]
    fn bin_dirs_skip_empty_or_relative_env() {
        assert!(bin_dirs_from(|_| None).is_empty());
        assert!(bin_dirs_from(|_| Some("".into())).is_empty());
        assert!(bin_dirs_from(|_| Some(r"rel\dir".into())).is_empty());
        let dirs = bin_dirs_from(|var| (var == "APPDATA").then(|| r"C:\a".into()));
        assert_eq!(dirs, vec![PathBuf::from(r"C:\a\npm")]);
    }

    #[test]
    fn taskkill_absolute_only_with_absolute_system_root() {
        assert_eq!(
            taskkill_program(Some(r"C:\Windows".into())),
            PathBuf::from(r"C:\Windows\System32\taskkill.exe")
        );
        for root in [None, Some(""), Some("Windows")] {
            assert_eq!(
                taskkill_program(root.map(Into::into)),
                PathBuf::from("taskkill")
            );
        }
    }
}
