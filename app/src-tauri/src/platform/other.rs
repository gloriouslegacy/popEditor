// platform(Windows 외): mod.rs 가 `#[cfg(not(windows))]` 로 고르는 구현. 시그니처·설명은 mod.rs.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// Linux 밖(Mac 등, V5 전까지 개발용)은 기본 대화상자 수단을 두지 않고 로그만 남긴다.
pub(super) fn fatal_dialog(message: &str) {
    #[cfg(target_os = "linux")]
    super::linux::fatal_dialog(message);
    #[cfg(not(target_os = "linux"))]
    log::warn!(target: "platform", "fatal dialog unsupported on this OS, logged only message={message:?}");
}

pub(super) fn os_language_tag() -> String {
    tag_from_env(|var| std::env::var_os(var).map(|v| v.to_string_lossy().into_owned()))
}

/// POSIX 로캘 우선순위대로 처음 비지 않은 값. 빈 값은 설정 안 함과 같다.
fn tag_from_env(env: impl Fn(&str) -> Option<String>) -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(env)
        .find(|v| !v.is_empty())
        .unwrap_or_default()
}

pub(super) fn exe_names(cmd: &str) -> Vec<OsString> {
    vec![cmd.into()]
}

pub(super) fn known_bin_dirs() -> Vec<PathBuf> {
    bin_dirs_from(std::env::var_os("HOME"))
}

/// HOME 값이 비었거나 상대 경로면(작업 폴더 기준 탐색이 되므로) 알려진 폴더를 두지 않는다.
fn bin_dirs_from(home: Option<OsString>) -> Vec<PathBuf> {
    match home.map(PathBuf::from) {
        Some(home) if home.is_absolute() => {
            vec![home.join(".local/bin"), home.join(".npm-global/bin")]
        }
        _ => Vec::new(),
    }
}

/// 자식을 새 프로세스 그룹(pgid = 자식 pid)의 리더로 띄워 kill_tree 가 손자까지 한 번에 죽이게 한다.
pub(super) fn prepare_child(cmd: &mut Command) {
    cmd.process_group(0);
    #[cfg(target_os = "linux")]
    super::linux::clean_appimage_env(cmd);
}

/// std 에 killpg 가 없어 `kill` 명령으로 그룹 전체에 SIGKILL 을 보낸다(libc 새 의존·unsafe 없이).
/// PATH 조작을 피하려고 `/bin/kill` 이 있으면 그것을 쓴다.
pub(super) fn kill_command(pid: u32) -> Command {
    let kill = std::path::Path::new("/bin/kill");
    let program = if kill.is_file() {
        kill
    } else {
        "kill".as_ref()
    };
    let mut cmd = Command::new(program);
    cmd.args(["-KILL", "--", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    prepare_child(&mut cmd);
    cmd
}

/// 자식을 아직 거두지 않았으므로 그 pid·pgid 는 재사용되지 않는다.
pub(super) fn kill_tree(child: &mut Child) -> std::io::Result<()> {
    let pid = child.id();
    match kill_command(pid).status() {
        Ok(s) if s.success() => log::debug!(target: "platform", "process group killed pgid={pid}"),
        other => {
            log::warn!(target: "platform", "process group kill failed pgid={pid} result={other:?}, killing child only, grandchild processes may remain");
            child.kill()?;
        }
    }
    child.wait().map(drop)
}

pub(super) fn limit_own_memory(bytes: usize) -> std::io::Result<()> {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `lim` 은 이 함수의 지역 값이고 getrlimit 은 그 포인터에만 쓴다.
    if unsafe { libc::getrlimit(libc::RLIMIT_AS, &mut lim) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // 이미 걸린 soft·hard 중 낮은 쪽보다 올리지 않는다(soft 를 높이면 상한이 풀린다).
    let cap = (bytes as libc::rlim_t).min(lim.rlim_cur).min(lim.rlim_max);
    let lim = libc::rlimit {
        rlim_cur: cap,
        rlim_max: cap,
    };
    // SAFETY: `lim` 은 살아 있는 지역 값이고 setrlimit 은 읽기만 한다.
    if unsafe { libc::setrlimit(libc::RLIMIT_AS, &lim) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

// shortcut: macOS 는 `libpdfium.dylib` 이지만 Mac 은 가능성만이라 Unix 공통 이름 하나, Mac 지원 때 나눈다.
pub(super) fn pdfium_library_name() -> &'static str {
    "libpdfium.so"
}

pub(super) fn open_url(url: &str) -> std::io::Result<()> {
    xdg_open(url.as_ref())
}

pub(super) fn open_folder(path: &Path) -> std::io::Result<()> {
    xdg_open(path.as_os_str())
}

// shortcut: macOS 는 `open` 이지만 Mac 은 가능성만이라 Unix 공통으로 `xdg-open`, Mac 지원 때 나눈다.
fn xdg_open(target: &OsStr) -> std::io::Result<()> {
    let mut child = open_command("xdg-open".as_ref(), target).spawn()?;
    // xdg-open 은 브라우저를 처음 띄우면 그 종료까지 기다리기도 해서 다른 스레드에서 거둔다.
    std::thread::spawn(move || match child.wait() {
        Ok(s) if s.success() => log::debug!(target: "platform", "xdg-open finished"),
        other => log::warn!(target: "platform", "xdg-open did not open target result={other:?}"),
    });
    Ok(())
}

/// 셸 없이 인자는 URL·폴더 경로 하나, 환경은 다른 자식처럼 `prepare_child` 로 정리한다(T1.7).
pub(super) fn open_command(program: &Path, target: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::new(program);
    cmd.arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    prepare_child(&mut cmd);
    cmd
}

#[cfg(target_os = "linux")]
pub(super) use super::linux::font_dirs;

// shortcut: Linux 밖 Unix(Mac 은 가능성만)는 읽을 PC 폰트 폴더를 두지 않는다, Mac 지원 때
// `/System/Library/Fonts`·`/Library/Fonts`·`~/Library/Fonts` 를 넣는다.
#[cfg(not(target_os = "linux"))]
pub(super) fn font_dirs() -> Vec<PathBuf> {
    Vec::new()
}

/// O_NONBLOCK 은 일반 파일 읽기에는 영향이 없어 연 뒤 그대로 둔다.
pub(super) fn open_font_file(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;

    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
}

pub(super) fn check_output_path(path: &Path) -> Result<(), super::PathLimit> {
    let name = path.file_name().unwrap_or_default();
    super::check_lengths(
        name.as_bytes().len(),
        path.as_os_str().as_bytes().len(),
        super::UNIX_MAX,
    )
}

/// 테스트용 자격 증명 대역(프로세스 메모리 맵). `cargo test` 가 개발자의 실제 키링을 건드리지 않게 한다.
#[cfg(test)]
pub(super) mod cred {
    use crate::platform::CredStatus;
    use std::collections::HashMap;

    static CREDS: std::sync::LazyLock<std::sync::Mutex<HashMap<String, String>>> =
        std::sync::LazyLock::new(Default::default);

    /// 락이 오염돼도 계속 쓴다: 맵 연산은 한 번에 끝나 반쯤 바뀐 상태가 없다.
    fn creds() -> std::sync::MutexGuard<'static, HashMap<String, String>> {
        CREDS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn cred_write(target: &str, secret: &str) -> std::io::Result<()> {
        creds().insert(target.to_owned(), secret.to_owned());
        Ok(())
    }

    pub(crate) fn cred_read(target: &str) -> std::io::Result<Option<String>> {
        Ok(creds().get(target).cloned())
    }

    pub(crate) fn cred_delete(target: &str) -> std::io::Result<()> {
        creds().remove(target);
        Ok(())
    }

    pub(crate) fn cred_status(target: &str) -> std::io::Result<CredStatus> {
        Ok(match creds().contains_key(target) {
            true => CredStatus::Readable,
            false => CredStatus::Missing,
        })
    }

    pub(crate) fn cred_unlock() -> std::io::Result<bool> {
        Ok(true)
    }
}

/// Linux 밖(Mac 등)은 키 저장소가 없다: 저장한 척하지 않고 저장·읽기·삭제는 Unsupported, 상태는 항상 없음.
#[cfg(not(any(test, target_os = "linux")))]
pub(super) mod cred {
    use crate::platform::CredStatus;

    pub(crate) fn cred_status(_target: &str) -> std::io::Result<CredStatus> {
        Ok(CredStatus::Missing)
    }

    pub(crate) fn cred_unlock() -> std::io::Result<bool> {
        Ok(true)
    }

    pub(crate) fn cred_write(_target: &str, _secret: &str) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    pub(crate) fn cred_read(_target: &str) -> std::io::Result<Option<String>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    pub(crate) fn cred_delete(_target: &str) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
pub(super) fn write_fake_cli(dir: &std::path::Path, name: &str, script_body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{script_body}\n")).expect("write fake cli");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("chmod fake cli");
    path
}

#[cfg(test)]
#[path = "other_tests.rs"]
mod tests;
