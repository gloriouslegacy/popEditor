// ai 실행: CLI 를 한 번 띄워 출력을 모으고, 마감을 넘기면 자식 트리를 죽인다(f2-ai-structure §1 exec).
// 키 원문은 `env_set` 으로만 넘긴다. argv·로그·결과에는 두지 않는다(spec F2 T2.3).
use super::provider::CliOutput;
use crate::platform;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// 종료·마감 확인 간격.
const POLL: Duration = Duration::from_millis(10);
/// kill_tree 뒤 출력 스레드가 파이프 끝을 볼 때까지 기다리는 상한(손자가 남아도 무한 대기하지 않게).
const KILL_GRACE: Duration = Duration::from_secs(1);
/// 제공자 표의 키 env 와 함께 실행마다 항상 지우는 AI 키 env(표에 없거나 [모름]인 제공자 키까지 상속 차단).
const KNOWN_KEY_ENVS: [&str; 4] = [
    "ANTHROPIC_API_KEY",
    "OPENAI_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
];

/// 한 스트림에서 보관한 바이트와 상한 초과 여부.
type Drained = io::Result<(Vec<u8>, bool)>;

/// 실행 한 번의 입력. Debug 를 derive 하지 않는다: `env_set` 에 키 원문이 들어 있다.
pub(crate) struct ExecSpec {
    pub program: PathBuf,
    /// 고정 인자만(`'static` 이라 사용자 문자열은 타입상 못 들어온다) — 프롬프트는 stdin, 키는 env_set.
    /// F6 에서 동적 인자(모델 이름 등)가 필요해지면 그때 타입을 다시 정한다.
    pub args: &'static [&'static str],
    /// None 이면 stdin 을 null 로 연다(입력을 기다리지 않게).
    pub stdin: Option<Vec<u8>>,
    /// 키 값은 여기로만 넘긴다(API 키 방식일 때만).
    pub env_set: Vec<(String, String)>,
    /// 계정 로그인 방식이면 그 제공자의 키 env 이름. 알려진 키 env 를 지운 뒤, `env_set` 보다 먼저 적용한다.
    pub env_remove: Vec<String>,
    /// 절대 경로인 기존 폴더만(아니면 `Failed(InvalidInput)`). 비공개 임시 하위 폴더를 만드는 건 호출자(status.rs) 몫.
    pub cwd: PathBuf,
    pub deadline: Duration,
    /// stdout·stderr 각각 보관할 최대 바이트. 넘는 부분은 읽어서 버리고 `truncated` 로 표시한다.
    pub max_output: usize,
}

/// 프로세스가 뜬 경우의 결과. `timed_out` 이면 `out.code` 는 None.
pub(crate) struct ExecOutput {
    pub out: CliOutput,
    pub timed_out: bool,
    pub truncated: bool,
    pub elapsed: Duration,
}

/// Debug 를 derive 하지 않는다: `CliOutput` 에 개인정보가 들어 있을 수 있다.
pub(crate) enum ExecResult {
    /// 정상 종료·마감 초과 모두.
    Ran(ExecOutput),
    /// 실행 파일 없음(미설치).
    NotFound,
    /// 그 밖의 spawn·대기 실패(권한 없음 등).
    Failed(io::Error),
}

pub(crate) fn run(spec: &ExecSpec) -> ExecResult {
    let spawned = validate(spec).and_then(|()| {
        let mut cmd = Command::new(&spec.program);
        configure(&mut cmd, spec);
        cmd.spawn()
    });
    collect(spawned, spec)
}

/// 상대 program 은 PATH·작업 폴더 탐색이 되고, 없는 cwd 는 spawn 이 NotFound 를 내 미설치로 오분류된다.
fn validate(spec: &ExecSpec) -> io::Result<()> {
    let invalid = |msg: &str| Err(io::Error::new(io::ErrorKind::InvalidInput, msg));
    if !spec.program.is_absolute() {
        return invalid("program is not an absolute path");
    }
    if !(spec.cwd.is_absolute() && spec.cwd.is_dir()) {
        return invalid("cwd is not an absolute existing directory");
    }
    Ok(())
}

fn configure(cmd: &mut Command, spec: &ExecSpec) {
    let stdin = match spec.stdin {
        Some(_) => Stdio::piped(),
        None => Stdio::null(),
    };
    cmd.args(spec.args)
        .current_dir(&spec.cwd)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let table = super::PROVIDERS.iter().filter_map(|p| p.spec().key_env);
    let removed = spec.env_remove.iter().map(String::as_str);
    for name in KNOWN_KEY_ENVS.into_iter().chain(table).chain(removed) {
        cmd.env_remove(name);
    }
    cmd.envs(spec.env_set.iter().map(|(k, v)| (k, v)));
    platform::prepare_child(cmd);
}

fn collect(spawned: io::Result<Child>, spec: &ExecSpec) -> ExecResult {
    let start = Instant::now();
    let result = match spawned {
        Ok(child) => supervise(child, spec, start),
        Err(e) if e.kind() == io::ErrorKind::NotFound => ExecResult::NotFound,
        Err(e) => ExecResult::Failed(e),
    };
    log_result(spec, &result, start.elapsed());
    result
}

fn supervise(mut child: Child, spec: &ExecSpec, start: Instant) -> ExecResult {
    feed_stdin(&mut child, spec.stdin.clone());
    let cap = spec.max_output;
    let readers = [
        reader(child.stdout.take().expect("stdout piped by configure"), cap),
        reader(child.stderr.take().expect("stderr piped by configure"), cap),
    ];
    let (status, timed_out) = match wait(&mut child, &readers, spec.deadline, start) {
        Ok(v) => v,
        Err(e) => {
            reap(&mut child);
            return ExecResult::Failed(e);
        }
    };
    let ((stdout, over_out), (stderr, over_err)) = match readers.map(finish) {
        [Ok(out), Ok(err)] => (out, err),
        [Err(e), _] | [_, Err(e)] => return ExecResult::Failed(e),
    };
    let out = CliOutput {
        code: status.and_then(|s| s.code()),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    };
    ExecResult::Ran(ExecOutput {
        out,
        timed_out,
        truncated: over_out || over_err,
        elapsed: start.elapsed(),
    })
}

/// 자식이 읽지 않아도 파이프 버퍼에서 멈추지 않게 별도 스레드에서 쓰고, 다 쓰면 닫는다(EOF).
fn feed_stdin(child: &mut Child, input: Option<Vec<u8>>) {
    let (Some(mut pipe), Some(bytes)) = (child.stdin.take(), input) else {
        return;
    };
    thread::spawn(move || {
        if let Err(e) = pipe.write_all(&bytes) {
            log::debug!(target: "ai", "stdin closed before all input was written error_kind={:?}", e.kind());
        }
    });
}

fn reader(src: impl Read + Send + 'static, cap: usize) -> JoinHandle<Drained> {
    thread::spawn(move || drain(src, cap))
}

/// `cap` 바이트까지 보관하고 나머지는 끝까지 읽어 버린다(자식이 쓰기에서 막히지 않게).
fn drain(mut src: impl Read, cap: usize) -> Drained {
    let mut kept = Vec::new();
    (&mut src).take(cap as u64).read_to_end(&mut kept)?;
    let rest = io::copy(&mut src, &mut io::sink())?;
    Ok((kept, rest > 0))
}

/// 자식 종료를 기다린다. 끝나면 출력 파이프가 닫히길 KILL_GRACE 까지 더 기다려 `(Some, false)`(손자가 파이프를
/// 쥐고 있어도 마감까지 끌지 않고, 이미 거둔 자식에 kill_tree 를 부르지 않는다). 마감을 넘기면 트리를 죽이고 `(None, true)`.
fn wait(
    child: &mut Child,
    readers: &[JoinHandle<Drained>],
    deadline: Duration,
    start: Instant,
) -> io::Result<(Option<ExitStatus>, bool)> {
    let settle = || {
        let grace = Instant::now();
        while !readers.iter().all(JoinHandle::is_finished) && grace.elapsed() < KILL_GRACE {
            thread::sleep(POLL);
        }
    };
    while start.elapsed() < deadline {
        if let Some(status) = child.try_wait()? {
            settle();
            return Ok((Some(status), false));
        }
        thread::sleep(POLL);
    }
    platform::kill_tree(child)?;
    settle();
    Ok((None, true))
}

/// 대기 오류 뒤 고아가 남지 않게 자식을 한 번 죽이고 거둔다. 결과는 로그만(호출자는 원래 오류로 Failed).
fn reap(child: &mut Child) {
    let pid = child.id();
    match child.kill().and_then(|()| child.wait()) {
        Ok(_) => log::debug!(target: "ai", "child killed after wait error pid={pid}"),
        Err(e) => {
            log::warn!(target: "ai", "child kill after wait error failed pid={pid} error_kind={:?}", e.kind());
        }
    }
}

// shortcut: KILL_GRACE 안에 끝나지 않은 스트림(손자가 파이프를 쥔 채 남은 경우)은 모은 출력을 버리고
// 잘림으로 표시한다, 마감 초과 출력이 필요해지면(F6 부분 응답) 공유 버퍼로 바꾼다.
fn finish(handle: JoinHandle<Drained>) -> Drained {
    if handle.is_finished() {
        handle.join().expect("output reader thread panicked")
    } else {
        Ok((Vec::new(), true))
    }
}

/// args·env·출력은 남기지 않는다(키·개인정보). program 은 파일 이름만.
fn log_result(spec: &ExecSpec, result: &ExecResult, elapsed: Duration) {
    let program = spec.program.file_name().unwrap_or_default();
    let ms = elapsed.as_millis();
    match result {
        ExecResult::Ran(o) if o.timed_out => {
            log::warn!(target: "ai", "cli deadline exceeded, process tree killed program={program:?} exit=None elapsed_ms={ms} timed_out=true");
        }
        ExecResult::Ran(o) => {
            let exit = o.out.code;
            log::debug!(target: "ai", "cli finished program={program:?} exit={exit:?} elapsed_ms={ms} timed_out=false");
        }
        ExecResult::NotFound => {
            log::debug!(target: "ai", "cli not found program={program:?} elapsed_ms={ms}");
        }
        ExecResult::Failed(e) => {
            log::warn!(target: "ai", "cli spawn or wait failed program={program:?} elapsed_ms={ms} error={e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{collect, configure, run, ExecOutput, ExecResult, ExecSpec};
    use crate::platform;
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Duration;

    const SENTINEL: &str = "sk-test-SENTINEL-0000000000009f3a";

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
            args: &[],
            stdin: None,
            env_set: Vec::new(),
            env_remove: Vec::new(),
            cwd: cwd.to_path_buf(),
            deadline: Duration::from_secs(10),
            max_output: 64 * 1024,
        }
    }

    /// exec 경로(configure → collect)로 실행한다. 방금 쓴 파일의 ETXTBSY 는 spawn_fake_cli 가 재시도한다.
    fn exec(spec: &ExecSpec, pre: impl FnOnce(&mut Command)) -> ExecOutput {
        let mut cmd = Command::new(&spec.program);
        pre(&mut cmd);
        configure(&mut cmd, spec);
        match collect(platform::spawn_fake_cli(&mut cmd), spec) {
            ExecResult::Ran(out) => out,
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
        let r = exec(&s, |_| {});
        let pid_text = std::fs::read_to_string(dir.join("gc.pid")).expect("grandchild pid");
        let grandchild: u32 = pid_text.trim().parse().expect("pid");
        let gone = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            !alive(grandchild)
        });
        std::fs::remove_dir_all(&dir).expect("cleanup");

        assert!(r.elapsed < Duration::from_secs(2), "took {:?}", r.elapsed);
        assert!(r.timed_out && r.out.code.is_none());
        assert!(gone, "grandchild {grandchild} left");
    }

    #[test]
    fn child_exit_with_grandchild_holding_pipe_returns_real_code() {
        let body = "sleep 30 &\necho $! > gc.pid\nexit 3";
        let Some((dir, cli)) = fake("orphan", body) else {
            return;
        };
        let r = exec(&spec(cli, &dir), |_| {});
        let pid_text = std::fs::read_to_string(dir.join("gc.pid")).expect("grandchild pid");
        // 남은 손자(같은 그룹이지만 자식은 이미 거둠)는 pid 로 직접 SIGKILL 해 정리한다.
        let killed = Command::new("kill")
            .args(["-KILL", pid_text.trim()])
            .status();
        std::fs::remove_dir_all(&dir).expect("cleanup");

        assert!(r.elapsed < Duration::from_secs(2), "took {:?}", r.elapsed);
        assert_eq!((r.out.code, r.timed_out), (Some(3), false));
        assert!(killed.is_ok_and(|s| s.success()), "grandchild cleanup");
    }

    #[test]
    fn other_provider_keys_are_never_inherited() {
        let record =
            "for k in ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY GOOGLE_API_KEY; do\n\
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
        s.args = &["-p", "--output-format", "json"];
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
}
