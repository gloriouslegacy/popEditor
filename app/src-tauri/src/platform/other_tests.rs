use super::{bin_dirs_from, tag_from_env};
use crate::platform::{
    exe_names, kill_tree, known_bin_dirs, prepare_child, spawn_fake_cli, write_fake_cli,
};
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

    let child = spawn_fake_cli(Command::new(&path).arg("x").stdout(Stdio::piped()));
    let out = child.and_then(|c| c.wait_with_output());
    std::fs::remove_dir_all(&dir).expect("cleanup");
    let out = out.expect("run fake cli");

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

#[test]
fn cred_round_trip_overwrite_delete() {
    use crate::platform::{cred_delete, cred_read, cred_write};
    let t = "popeditor-test:roundtrip";
    cred_write(t, "sk-first").expect("write");
    assert_eq!(cred_read(t).expect("read").as_deref(), Some("sk-first"));
    cred_write(t, "sk-second").expect("overwrite");
    assert_eq!(cred_read(t).expect("read").as_deref(), Some("sk-second"));
    cred_delete(t).expect("delete");
    assert_eq!(cred_read(t).expect("read"), None);
    cred_delete(t).expect("delete missing is ok");
}

#[test]
fn cred_injected_write_failure_keeps_old_value_and_hides_secret() {
    use crate::platform::{cred_fail_next_write, cred_read, cred_write};
    let t = "popeditor-test:inject";
    cred_write(t, "sk-old-value").expect("write");
    cred_fail_next_write(t);
    let err = cred_write(t, "sk-new-secret").expect_err("injected failure");
    assert_eq!(cred_read(t).expect("read").as_deref(), Some("sk-old-value"));
    for text in [err.to_string(), format!("{err:?}")] {
        assert!(!text.contains("sk-new-secret"), "{text}");
    }
    cred_write(t, "sk-new-secret").expect("injection is one-shot");
    assert_eq!(
        cred_read(t).expect("read").as_deref(),
        Some("sk-new-secret")
    );
}

#[test]
fn os_language_follows_lc_all_lc_messages_lang_and_skips_empty() {
    use crate::error::Lang::{self, En, Ko};
    let lang = |pairs: &[(&str, &str)]| {
        let get = |v: &str| Some(pairs.iter().find(|p| p.0 == v)?.1.to_owned());
        Lang::from_tag(&tag_from_env(get))
    };
    let ko = "ko_KR.UTF-8";
    assert_eq!(lang(&[("LC_ALL", ko), ("LANG", "en_US.UTF-8")]), Ko);
    assert_eq!(lang(&[("LC_ALL", "C"), ("LC_MESSAGES", ko)]), En);
    assert_eq!(lang(&[("LC_MESSAGES", ko), ("LANG", "C")]), Ko);
    assert_eq!(lang(&[("LC_ALL", ""), ("LANG", ko)]), Ko);
    assert_eq!(lang(&[("LC_MESSAGES", ""), ("LANG", "")]), En);
}

#[test]
fn output_name_over_255_bytes_is_name_limit_and_hangul_counts_3_bytes() {
    use crate::platform::{check_output_path, PathLimit};
    let check = |name: String| check_output_path(&std::path::Path::new("/out").join(name));
    assert_eq!(check("a".repeat(255)), Ok(()));
    assert_eq!(check("a".repeat(256)), Err(PathLimit::Name));
    assert_eq!(check(format!("{}.png", "가".repeat(83))), Ok(()));
    assert_eq!(
        check(format!("{}.png", "가".repeat(84))),
        Err(PathLimit::Name)
    );
}

#[test]
fn output_path_over_4095_bytes_is_path_limit() {
    use crate::platform::{check_output_path, PathLimit};
    let path = |len: usize| {
        let mut s = format!("/{}", "a".repeat(200)).repeat(20);
        s.push('/');
        s.push_str(&"b".repeat(len - s.len()));
        std::path::PathBuf::from(s)
    };
    assert_eq!(check_output_path(&path(4095)), Ok(()));
    assert_eq!(check_output_path(&path(4096)), Err(PathLimit::Path));
}

#[test]
fn bin_dirs_skip_empty_relative_or_missing_home() {
    for home in [None, Some(""), Some("."), Some("rel/home")] {
        assert!(bin_dirs_from(home.map(Into::into)).is_empty(), "{home:?}");
    }
    assert_eq!(
        bin_dirs_from(Some("/h".into())),
        vec![
            std::path::PathBuf::from("/h/.local/bin"),
            "/h/.npm-global/bin".into()
        ]
    );
}
