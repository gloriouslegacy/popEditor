// ai exec 테스트(exec.rs 의 `mod tests`). 가짜 CLI 는 platform `write_fake_cli`(Linux 만, Windows 는 단계 7 .cmd 판).
use super::{collect, configure, finish, run, Drained, ExecOutput, ExecResult, ExecSpec};
use crate::platform;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SENTINEL: &str = "sk-test-SENTINEL-0000000000009f3a";
const PROMPT: &str = "PROMPT-MARKER-7c1e";

/// 테스트마다 자기 폴더에 가짜 CLI `cli` 를 쓴다. 반환: (폴더, 실행 파일).
/// sh 본문을 못 쓰는 OS 면 None — 호출 테스트는 조기 반환한다(Windows 미수행(단계 7 .cmd 판)).
fn fake(tag: &str, body: &str) -> Option<(PathBuf, PathBuf)> {
    if !platform::fake_cli_supported() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("popeditor-exec-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create dir");
    let cli = platform::write_fake_cli(&dir, "cli", body);
    Some((dir, cli))
}

fn spec(program: PathBuf, cwd: &Path) -> ExecSpec {
    ExecSpec {
        program,
        args: Vec::new(),
        stdin: None,
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: cwd.to_path_buf(),
        deadline: Duration::from_secs(10),
        max_output: 64 * 1024,
        cancel: None,
    }
}

/// exec 경로(configure → collect)로 실행한다. 방금 쓴 파일의 ETXTBSY 는 spawn_fake_cli 가 재시도한다.
fn exec_result(spec: &ExecSpec, pre: impl FnOnce(&mut Command)) -> ExecResult {
    let mut cmd = Command::new(&spec.program);
    pre(&mut cmd);
    configure(&mut cmd, spec);
    collect(platform::spawn_fake_cli(&mut cmd), spec)
}

fn exec(spec: &ExecSpec, pre: impl FnOnce(&mut Command)) -> ExecOutput {
    match exec_result(spec, pre) {
        ExecResult::Ran(out) => out,
        ExecResult::Cancelled => panic!("fake cli cancelled"),
        ExecResult::NotFound => panic!("fake cli not found"),
        ExecResult::Failed(e) => panic!("fake cli failed: {e}"),
    }
}

/// /proc 에 있고 좀비(Z)가 아니면 살아 있다. `fake` 가 Some 일 때(/proc 있는 OS)만 불린다.
fn alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
        !s.rsplit_once(") ")
            .is_some_and(|(_, st)| st.starts_with('Z'))
    })
}

/// 가짜 CLI 가 적은 pid. 아직 없거나 쓰는 중이면 None.
fn read_pid(path: &Path) -> Option<u32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

#[test]
fn collects_stdout_stderr_exit_code_and_stdin() {
    let Some((dir, cli)) = fake("io", "cat\necho err >&2\nexit 7") else {
        return;
    };
    let mut with_input = spec(cli.clone(), &dir);
    with_input.stdin = Some(b"hello\n".to_vec());
    let fed = exec(&with_input, |_| {});
    let null = exec(&spec(cli, &dir), |_| {});
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(
        (fed.out.code, fed.out.stdout.as_str()),
        (Some(7), "hello\n")
    );
    assert_eq!(fed.out.stderr, "err\n");
    assert!(!fed.timed_out && !fed.truncated);
    assert_eq!((null.out.code, null.out.stdout.as_str()), (Some(7), ""));
}

#[test]
fn deadline_kills_child_and_grandchild() {
    let Some((dir, cli)) = fake("deadline", "sleep 30 &\necho $! > gc.pid\nwait") else {
        return;
    };
    let mut s = spec(cli, &dir);
    s.deadline = Duration::from_secs(1);
    let start = Instant::now();
    let r = exec(&s, |_| {});
    let took = start.elapsed();
    let pid_text = std::fs::read_to_string(dir.join("gc.pid")).expect("grandchild pid");
    let grandchild: u32 = pid_text.trim().parse().expect("pid");
    let gone = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        !alive(grandchild)
    });
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert!(took < Duration::from_secs(2), "took {took:?}");
    assert!(r.timed_out && r.out.code.is_none());
    assert!(gone, "grandchild {grandchild} left");
}

/// T6.2(Linux): 취소하면 1초 안에 돌아오고 자식·손자 모두 남지 않는다.
#[test]
fn cancel_kills_child_and_grandchild_within_a_second() {
    let body = "echo $$ > child.pid\nsleep 600 &\necho $! > gc.pid\nwait";
    let Some((dir, cli)) = fake("cancel", body) else {
        return;
    };
    let flag = Arc::new(AtomicBool::new(false));
    let mut s = spec(cli, &dir);
    s.cancel = Some(Arc::clone(&flag));
    let runner = std::thread::spawn(move || exec_result(&s, |_| {}));
    let pids = (0..500).find_map(|_| {
        std::thread::sleep(Duration::from_millis(10));
        Some((
            read_pid(&dir.join("child.pid"))?,
            read_pid(&dir.join("gc.pid"))?,
        ))
    });
    let start = Instant::now();
    flag.store(true, Ordering::Relaxed);
    let cancelled = matches!(runner.join().expect("exec thread"), ExecResult::Cancelled);
    let returned = start.elapsed();
    let (child, grandchild) = pids.expect("child and grandchild pids written");
    let gone = loop {
        let gone = !alive(child) && !alive(grandchild);
        if gone || start.elapsed() >= Duration::from_secs(1) {
            break gone;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert!(cancelled, "result is not Cancelled");
    assert!(returned < Duration::from_secs(1), "took {returned:?}");
    assert!(gone, "child {child} or grandchild {grandchild} left");
}

#[test]
fn child_exit_with_grandchild_holding_pipe_returns_real_code() {
    let body = "sleep 30 &\necho $! > gc.pid\nexit 3";
    let Some((dir, cli)) = fake("orphan", body) else {
        return;
    };
    let start = Instant::now();
    let r = exec(&spec(cli, &dir), |_| {});
    let took = start.elapsed();
    let pid_text = std::fs::read_to_string(dir.join("gc.pid")).expect("grandchild pid");
    // 남은 손자(같은 그룹이지만 자식은 이미 거둠)는 pid 로 직접 SIGKILL 해 정리한다.
    let killed = Command::new("kill")
        .args(["-KILL", pid_text.trim()])
        .status();
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert!(took < Duration::from_secs(2), "took {took:?}");
    assert_eq!((r.out.code, r.timed_out), (Some(3), false));
    assert!(killed.is_ok_and(|s| s.success()), "grandchild cleanup");
}

#[test]
fn other_provider_keys_are_never_inherited() {
    let record = "for k in ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY GOOGLE_API_KEY; do\n\
        printenv $k > /dev/null && echo $k\n\
        done > record.txt\nexit 0";
    let Some((dir, cli)) = fake("keys", record) else {
        return;
    };
    let mut s = spec(cli, &dir);
    s.env_set = vec![("ANTHROPIC_API_KEY".into(), SENTINEL.into())];
    let r = exec(&s, |cmd| {
        for k in ["OPENAI_API_KEY", "GEMINI_API_KEY", "GOOGLE_API_KEY"] {
            cmd.env(k, "inherited-value");
        }
    });
    let got = std::fs::read_to_string(dir.join("record.txt")).expect("record");
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(r.out.code, Some(0));
    assert_eq!(got, "ANTHROPIC_API_KEY\n");
}

/// spec F2: 사용자 env 의 키·토큰·엔드포인트·백엔드 전환 변수는 계정 로그인(상태 확인과 같은 빈 env_set)·API 키
/// 방식 모두 자식에 없고, `CLAUDE_CODE_OAUTH_TOKEN` 은 남고, API 키 방식의 앱 키는 상속값이 아니라 앱 값으로 들어간다.
#[test]
fn endpoint_and_token_envs_are_stripped_but_oauth_token_kept() {
    const STRIPPED: [&str; 17] = [
        "ANTHROPIC_API_KEY",
        "OPENAI_API_KEY",
        "GEMINI_API_KEY",
        "GOOGLE_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_BASE_URL",
        "ANTHROPIC_CUSTOM_HEADERS",
        "ANTHROPIC_PROFILE",
        "ANTHROPIC_BEDROCK_BASE_URL",
        "ANTHROPIC_VERTEX_BASE_URL",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
        "CLAUDE_CODE_USE_FOUNDRY",
        "OPENAI_BASE_URL",
        "CODEX_API_KEY",
        "CODEX_ACCESS_TOKEN",
        "GOOGLE_GENAI_USE_VERTEXAI",
    ];
    let record = format!(
        "for k in {} CLAUDE_CODE_OAUTH_TOKEN; do printenv $k > /dev/null && echo $k; done\n\
         [ \"$ANTHROPIC_API_KEY\" = \"{SENTINEL}\" ] && echo app_key=yes\nexit 0",
        STRIPPED.join(" ")
    );
    let Some((dir, cli)) = fake("strip", &record) else {
        return;
    };
    let mut account = spec(cli, &dir);
    account.env_remove = vec!["ANTHROPIC_API_KEY".into()];
    let mut api_key = spec(account.program.clone(), &dir);
    api_key.env_set = vec![("ANTHROPIC_API_KEY".into(), SENTINEL.into())];
    let inherit = |cmd: &mut Command| {
        for k in STRIPPED.into_iter().chain(["CLAUDE_CODE_OAUTH_TOKEN"]) {
            cmd.env(k, "inherited-value");
        }
    };
    let got_account = exec(&account, inherit).out.stdout;
    let got_api_key = exec(&api_key, inherit).out.stdout;
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(got_account, "CLAUDE_CODE_OAUTH_TOKEN\n");
    assert_eq!(
        got_api_key,
        "ANTHROPIC_API_KEY\nCLAUDE_CODE_OAUTH_TOKEN\napp_key=yes\n"
    );
}

#[test]
fn key_only_in_env_and_removed_env_is_gone() {
    let record = "{ echo \"argv=$*\"\n\
        [ -n \"${ANTHROPIC_API_KEY+x}\" ] && echo set=yes || echo set=no\n\
        [ -n \"${OPENAI_API_KEY+x}\" ] && echo removed=no || echo removed=yes\n\
        } > record.txt";
    let Some((dir, cli)) = fake("env", record) else {
        return;
    };
    let mut s = spec(cli, &dir);
    s.args = ["-p", "--output-format", "json"].map(OsString::from).into();
    s.env_set = vec![("ANTHROPIC_API_KEY".into(), SENTINEL.into())];
    s.env_remove = vec!["OPENAI_API_KEY".into()];
    let r = exec(&s, |cmd| {
        cmd.env("OPENAI_API_KEY", "inherited-value");
    });
    let got = std::fs::read_to_string(dir.join("record.txt")).expect("record");
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(r.out.code, Some(0));
    assert_eq!(got, "argv=-p --output-format json\nset=yes\nremoved=yes\n");
    assert!(!got.contains(SENTINEL) && !r.out.stdout.contains(SENTINEL));
}

/// 동적 인자(공백 든 값·경로)는 그대로 argv 로, 프롬프트는 stdin 으로만 간다.
#[test]
fn prompt_goes_to_stdin_not_argv() {
    let body = "printf '%s\\n' \"$@\" > argv.txt\ncat > stdin.txt";
    let Some((dir, cli)) = fake("argv", body) else {
        return;
    };
    let mut s = spec(cli, &dir);
    s.args = vec!["--model".into(), "m 1".into(), dir.clone().into()];
    s.stdin = Some(format!("{PROMPT}\n").into_bytes());
    let r = exec(&s, |_| {});
    let argv = std::fs::read_to_string(dir.join("argv.txt")).expect("argv record");
    let stdin = std::fs::read_to_string(dir.join("stdin.txt")).expect("stdin record");
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(r.out.code, Some(0));
    assert_eq!(argv, format!("--model\nm 1\n{}\n", dir.display()));
    assert!(!argv.contains(PROMPT), "prompt leaked to argv: {argv}");
    assert_eq!(stdin, format!("{PROMPT}\n"));
}

#[test]
fn output_over_max_is_truncated_at_cap() {
    let Some((dir, cli)) = fake("big", "yes x | head -c 200000\nexit 0") else {
        return;
    };
    let mut s = spec(cli, &dir);
    s.max_output = 1024;
    let r = exec(&s, |_| {});
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert!(r.truncated && !r.timed_out);
    assert_eq!((r.out.code, r.out.stdout.len()), (Some(0), 1024));
}

#[test]
fn missing_program_is_not_found() {
    let dir = std::env::temp_dir();
    let missing = dir.join(format!("popeditor-no-such-cli-{}", std::process::id()));
    assert!(matches!(run(&spec(missing, &dir)), ExecResult::NotFound));
}

fn invalid_input(r: ExecResult) -> bool {
    matches!(r, ExecResult::Failed(e) if e.kind() == ErrorKind::InvalidInput)
}

#[test]
fn cwd_must_be_absolute_existing_dir() {
    let tmp = std::env::temp_dir();
    let missing = tmp.join(format!("popeditor-no-such-cli-{}", std::process::id()));
    let gone_dir = tmp.join(format!("popeditor-no-such-dir-{}", std::process::id()));
    // 검사가 없으면 없는 cwd 는 NotFound(미설치)로 보인다.
    assert!(invalid_input(run(&spec(missing.clone(), &gone_dir))));
    assert!(invalid_input(run(&spec(missing, Path::new("relative")))));
}

#[test]
fn relative_program_is_invalid_input() {
    let r = run(&spec(PathBuf::from("cli"), &std::env::temp_dir()));
    assert!(invalid_input(r));
}

/// 출력 스레드 패닉은 exec 를 패닉시키지 않고 오류(→ `Failed`)로 번역된다(baseline D6-1 join `expect` 금지).
#[test]
fn reader_thread_panic_becomes_error() {
    let handle = std::thread::spawn(|| -> Drained { panic!("injected reader panic") });
    while !handle.is_finished() {
        std::thread::sleep(Duration::from_millis(1));
    }
    let err = finish(handle).expect_err("panic is an error");
    assert_eq!(err.kind(), ErrorKind::Other);
}

/// CLI 자식과 PDF 그리기 자식이 같은 집합을 지운다. CLI 키 env 두 개도 그 안에 있다.
#[test]
fn cleared_envs_equal_secret_envs() {
    let got: Vec<_> = super::cleared_envs().collect();
    assert_eq!(got, crate::redact::SECRET_ENVS);
    for name in ["ANTHROPIC_API_KEY", "OPENAI_API_KEY"] {
        assert!(got.contains(&name), "{name} not cleared");
    }
}
