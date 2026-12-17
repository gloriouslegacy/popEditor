// platform(Windows): mod.rs 가 `#[cfg(windows)]` 로 고르는 구현. 시그니처·설명은 mod.rs.

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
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

/// 로캘 이름 최대 글자 수(NUL 포함, LOCALE_NAME_MAX_LENGTH). windows-sys 기능 추가 대신 값만 둔다.
const LOCALE_NAME_MAX_LENGTH: usize = 85;

/// 사용자 UI 언어(LANGID)를 로캘 이름(예 `ko-KR`)으로 바꾼다. 실패하면 WARN 후 빈 값(English).
pub(super) fn os_language_tag() -> String {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};

    let mut buf = [0u16; LOCALE_NAME_MAX_LENGTH];
    // SAFETY: LCIDToLocaleName 은 넘긴 길이 안에서만 `buf` 에 쓰고, 쓴 글자 수(NUL 포함)를 돌려준다(실패 0).
    let len = unsafe {
        LCIDToLocaleName(
            u32::from(GetUserDefaultUILanguage()),
            buf.as_mut_ptr(),
            buf.len() as i32,
            0,
        )
    };
    if len <= 0 {
        log::warn!(target: "platform", "ui language not read, using English err={}", std::io::Error::last_os_error());
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize - 1])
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

/// 새 Job Object 에 프로세스 메모리 상한을 걸고 자기 자신을 넣는다. 핸들을 닫아도 들어 있는 프로세스가 있는 동안
/// 상한은 남는다(KILL_ON_JOB_CLOSE 없음).
pub(super) fn limit_own_memory(bytes: usize) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_PROCESS_MEMORY,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    // SAFETY: 보안 속성·이름 없음(null)으로 이름 없는 Job 을 만든다.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: 정수·정수 구조체로만 된 C 구조체라 0 으로 채운 값이 유효하다.
    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
    info.ProcessMemoryLimit = bytes;
    let size = std::mem::size_of_val(&info) as u32;
    // SAFETY: `job` 은 위에서 연 유효한 핸들, `info` 는 호출 동안 살아 있고 크기를 함께 넘긴다.
    // GetCurrentProcess 는 닫을 필요 없는 의사 핸들이다.
    let set = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&info).cast(),
            size,
        ) != 0
            && AssignProcessToJobObject(job, GetCurrentProcess()) != 0
    };
    let err = std::io::Error::last_os_error();
    // SAFETY: `job` 은 위에서 연 핸들이고 여기서 한 번만 닫는다.
    unsafe { CloseHandle(job) };
    if set {
        Ok(())
    } else {
        Err(err)
    }
}

pub(super) fn pdfium_library_name() -> &'static str {
    "pdfium.dll"
}

pub(super) fn open_url(url: &str) -> std::io::Result<()> {
    shell_open(url.as_ref())
}

pub(super) fn open_folder(path: &Path) -> std::io::Result<()> {
    shell_open(path.as_os_str())
}

pub(super) fn font_dirs() -> Vec<PathBuf> {
    font_dirs_from(known_fonts_dir(), |var| std::env::var_os(var))
}

/// 시스템 폰트 폴더(알려진 폴더, 못 구하면 `%WINDIR%\Fonts`)와 사용자 폰트 폴더. 환경변수 값이 비었거나 상대 경로인
/// 항목은(작업 폴더 기준이 되므로) 뺀다.
pub(super) fn font_dirs_from(
    known: Option<PathBuf>,
    env: impl Fn(&str) -> Option<OsString>,
) -> Vec<PathBuf> {
    let under = |var: &str, rel: &str| {
        let base = PathBuf::from(env(var)?);
        base.is_absolute().then(|| base.join(rel))
    };
    known
        .or_else(|| under("WINDIR", "Fonts"))
        .into_iter()
        .chain(under("LOCALAPPDATA", r"Microsoft\Windows\Fonts"))
        .collect()
}

/// 경로 버퍼 글자 수(MAX_PATH, NUL 포함). windows-sys 기능 추가 대신 값만 둔다.
const MAX_PATH: usize = 260;

/// CSIDL_FONTS 는 알려진 폴더 FOLDERID_Fonts 와 같은 폴더다. SHGetKnownFolderPath 는 돌려준 버퍼를 CoTaskMemFree 로
/// 풀어야 해 windows-sys 기능(Win32_System_Com)을 더 켜야 하므로, 호출자 버퍼에 쓰는 SHGetFolderPathW 를 쓴다.
fn known_fonts_dir() -> Option<PathBuf> {
    use windows_sys::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_FONTS};

    let mut buf = [0u16; MAX_PATH];
    // SAFETY: SHGetFolderPathW 는 MAX_PATH 글자 버퍼에 NUL 로 끝나는 경로를 쓴다. 창·토큰 없음(null), 플래그 0 = 현재 경로.
    let hr = unsafe {
        SHGetFolderPathW(
            std::ptr::null_mut(),
            CSIDL_FONTS as i32,
            std::ptr::null_mut(),
            0,
            buf.as_mut_ptr(),
        )
    };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(MAX_PATH);
    let path = PathBuf::from(OsString::from_wide(&buf[..len]));
    if hr != 0 || !path.is_absolute() {
        log::warn!(target: "platform", "fonts known folder not read, falling back to WINDIR hr={hr:#x}");
        return None;
    }
    Some(path)
}

/// std 기본 공유 모드(읽기·쓰기·삭제 공유)로 연다. 링크는 호출자가 실제 경로를 확인해 넘긴다.
pub(super) fn open_font_file(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}

pub(super) fn check_output_path(path: &Path) -> Result<(), super::PathLimit> {
    let units = |s: &OsStr| s.encode_wide().count();
    super::check_lengths(
        units(path.file_name().unwrap_or_default()),
        units(path.as_os_str()),
        super::WINDOWS_MAX,
    )
}

/// `cmd /c start` 는 URL 안 `&` 를 명령 구분자로 해석하므로 쓰지 않는다. 반환값 32 이하가 실패(문서상 약속).
fn shell_open(target: &OsStr) -> std::io::Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide = |s: &OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (verb, file) = (wide("open".as_ref()), wide(target));
    // SAFETY: 두 버퍼는 NUL 로 끝나는 UTF-16 이고 호출이 끝날 때까지 살아 있다. 소유 창·인자·작업 폴더 없음(null).
    let code = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if code > 32 {
        log::debug!(target: "platform", "shell opened target");
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "ShellExecuteW failed code={code}"
        )))
    }
}

#[cfg(test)]
pub(super) fn write_fake_cli(dir: &std::path::Path, name: &str, script_body: &str) -> PathBuf {
    let path = dir.join(format!("{name}.cmd"));
    std::fs::write(&path, format!("@echo off\r\n{script_body}\r\n")).expect("write fake cli");
    path
}

#[cfg(test)]
mod tests {
    use super::{bin_dirs_from, check_output_path, taskkill_program};
    use crate::platform::PathLimit;
    use std::path::{Path, PathBuf};

    #[test]
    fn output_path_over_max_path_is_path_limit() {
        let path = |n: usize| format!(r"C:\out\{}", "가".repeat(n));
        assert_eq!(check_output_path(Path::new(&path(252))), Ok(()));
        assert_eq!(
            check_output_path(Path::new(&path(253))),
            Err(PathLimit::Path)
        );
    }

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
