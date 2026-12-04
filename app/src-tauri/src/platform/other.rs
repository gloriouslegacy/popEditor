// platform(Windows 외): mod.rs 가 `#[cfg(not(windows))]` 로 고르는 구현. 시그니처·설명은 mod.rs.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// Windows 외 OS(V5 전까지 개발용): 기본 대화상자 수단을 두지 않고 로그만 남긴다.
pub(super) fn fatal_dialog(message: &str) {
    log::warn!(target: "platform", "fatal dialog unsupported on this OS, logged only message={message}");
}

pub(super) fn exe_names(cmd: &str) -> Vec<OsString> {
    vec![cmd.into()]
}

pub(super) fn known_bin_dirs() -> Vec<PathBuf> {
    std::env::var_os("HOME")
        .map(|home| {
            let home = PathBuf::from(home);
            vec![home.join(".local/bin"), home.join(".npm-global/bin")]
        })
        .unwrap_or_default()
}

/// 자식을 새 프로세스 그룹(pgid = 자식 pid)의 리더로 띄워 kill_tree 가 손자까지 한 번에 죽이게 한다.
pub(super) fn prepare_child(cmd: &mut Command) {
    cmd.process_group(0);
}

/// std 에 killpg 가 없어 `kill` 명령으로 그룹 전체에 SIGKILL 을 보낸다(libc 새 의존·unsafe 없이).
/// 자식을 아직 거두지 않았으므로 그 pid·pgid 는 재사용되지 않는다.
pub(super) fn kill_tree(child: &mut Child) -> std::io::Result<()> {
    let pid = child.id();
    let group = Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match group {
        Ok(s) if s.success() => log::debug!(target: "platform", "process group killed pgid={pid}"),
        other => {
            log::warn!(target: "platform", "process group kill failed pgid={pid} result={other:?}, killing child only");
            child.kill()?;
        }
    }
    child.wait().map(drop)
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
mod tests {
    use crate::platform::{exe_names, kill_tree, known_bin_dirs, prepare_child, write_fake_cli};
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// /proc 에 있고 좀비(Z)가 아니면 살아 있다. 좀비는 실행 중이 아니고 거두는 쪽(init 등)의 몫이다.
    fn alive(pid: u32) -> bool {
        match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(stat) => !stat
                .rsplit_once(") ")
                .is_some_and(|(_, s)| s.starts_with('Z')),
            Err(_) => false,
        }
    }

    fn gone_within(pid: u32, limit: Duration) -> bool {
        let start = Instant::now();
        while alive(pid) {
            if start.elapsed() > limit {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    #[test]
    fn kill_tree_removes_child_and_grandchild() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 30 & echo $!; wait"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        prepare_child(&mut cmd);
        let mut child = cmd.spawn().expect("spawn sh");
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("stdout"))
            .read_line(&mut line)
            .expect("read grandchild pid");
        let (pid, grandchild) = (child.id(), line.trim().parse::<u32>().expect("pid"));
        assert!(alive(pid) && alive(grandchild), "both running before kill");

        kill_tree(&mut child).expect("kill_tree");

        assert!(!alive(pid), "child reaped by kill_tree");
        let gone = gone_within(grandchild, Duration::from_secs(2));
        assert!(gone, "grandchild {grandchild} left");
    }

    #[test]
    fn fake_cli_prints_stdout_and_exit_code() {
        let dir = std::env::temp_dir().join(format!("popeditor-fakecli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create dir");
        let path = write_fake_cli(&dir, "claude", "echo \"hello $1\"\nexit 3");

        let out = Command::new(&path).arg("x").output().expect("run fake cli");
        std::fs::remove_dir_all(&dir).expect("cleanup");

        assert_eq!(String::from_utf8_lossy(&out.stdout), "hello x\n");
        assert_eq!(out.status.code(), Some(3));
    }

    #[test]
    fn exe_names_and_known_bin_dirs() {
        assert_eq!(exe_names("codex"), vec![std::ffi::OsString::from("codex")]);
        let home = std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME set"));
        assert_eq!(
            known_bin_dirs(),
            vec![home.join(".local/bin"), home.join(".npm-global/bin")]
        );
    }
}
