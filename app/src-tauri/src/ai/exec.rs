// ai 실행: CLI 를 한 번 띄워 출력을 모으고, 마감을 넘기거나 취소되면 자식 트리를 죽인다(f2-ai-structure §1 exec,
// s4-structure §3 취소). 키 원문은 `env_set` 으로만 넘긴다. argv·로그·결과에는 두지 않는다(spec F2 T2.3).
use super::provider::CliOutput;
use crate::platform;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// 종료·마감 확인 간격.
const POLL: Duration = Duration::from_millis(10);
/// kill_tree 뒤 출력 스레드가 파이프 끝을 볼 때까지 기다리는 상한(손자가 남아도 무한 대기하지 않게).
const KILL_GRACE: Duration = Duration::from_secs(1);
/// 제공자 표의 키 env 와 함께 실행마다 항상 지우는 AI 키·토큰·엔드포인트·백엔드 전환 env(표에 없거나 [모름]인
/// 제공자 키까지 상속 차단, 다른 과금·엔드포인트로 새지 않게). 계정 로그인 수단 `CLAUDE_CODE_OAUTH_TOKEN` 은 넣지 않는다.
/// Windows 는 std `Command` 의 env 이름 비교가 대소문자를 무시하므로 OS 분기가 필요 없다.
const KNOWN_KEY_ENVS: [&str; 17] = [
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

/// 한 스트림에서 보관한 바이트와 상한 초과 여부.
type Drained = io::Result<(Vec<u8>, bool)>;

/// 실행 한 번의 입력. Debug 를 derive 하지 않는다: `env_set` 에 키 원문이 들어 있다.
pub(crate) struct ExecSpec {
    pub program: PathBuf,
    /// 앱이 만든 값만(고정 인자·스키마·작업 폴더 경로 등). 사용자 문자열(프롬프트)은 stdin, 키는 env_set.
    pub args: Vec<OsString>,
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
    /// true 가 되면 다음 폴링(POLL)에서 트리를 죽이고 `Cancelled`. None 이면 마감까지 기다린다.
    pub cancel: Option<Arc<AtomicBool>>,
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
    /// 취소 플래그를 보고 트리를 죽였다(출력은 버린다).
    Cancelled,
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
    cmd.args(&spec.args)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    base(cmd, &spec.cwd);
    for name in &spec.env_remove {
        cmd.env_remove(name);
    }
    cmd.envs(spec.env_set.iter().map(|(k, v)| (k, v)));
    platform::prepare_child(cmd);
}

/// CLI 자식 공통 준비: 작업 폴더·상속 키 env 제거(로그인 프로세스 `auth::cli_login` 도 같은 정리를 쓴다).
/// 호출자는 인자·표준 입출력·env 를 정한 뒤 `platform::prepare_child` 를 부른다.
pub(super) fn base_command(program: &Path, cwd: &Path) -> Command {
    let mut cmd = Command::new(program);
    base(&mut cmd, cwd);
    cmd
}

fn base(cmd: &mut Command, cwd: &Path) {
    cmd.current_dir(cwd);
    for name in cleared_envs() {
        cmd.env_remove(name);
    }
}

/// 실행마다 지우는 env 이름(`KNOWN_KEY_ENVS` + 제공자 표 키 env). 가짜 CLI 기록도 이 목록만 쓴다.
pub(crate) fn cleared_envs() -> impl Iterator<Item = &'static str> {
    let table = super::PROVIDERS.iter().filter_map(|p| p.spec().key_env);
    KNOWN_KEY_ENVS.into_iter().chain(table)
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
    let (status, timed_out) = match wait(&mut child, &readers, spec, start) {
        Ok(End::Exited(s)) => (Some(s), false),
        Ok(End::TimedOut) => (None, true),
        Ok(End::Cancelled) => return ExecResult::Cancelled,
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

/// 대기가 끝난 사유.
enum End {
    Exited(ExitStatus),
    TimedOut,
    Cancelled,
}

/// 자식 종료를 기다린다. 끝나면 출력 파이프가 닫히길 KILL_GRACE 까지 더 기다려 `Exited`(손자가 파이프를
/// 쥐고 있어도 마감까지 끌지 않고, 이미 거둔 자식에 kill_tree 를 부르지 않는다). 취소 플래그를 보면 트리를 죽이고
/// 출력을 기다리지 않고 `Cancelled`. 마감을 넘기면 트리를 죽이고 `TimedOut`.
fn wait(
    child: &mut Child,
    readers: &[JoinHandle<Drained>],
    spec: &ExecSpec,
    start: Instant,
) -> io::Result<End> {
    let settle = || {
        let grace = Instant::now();
        while !readers.iter().all(JoinHandle::is_finished) && grace.elapsed() < KILL_GRACE {
            thread::sleep(POLL);
        }
    };
    let cancelled = || {
        spec.cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed))
    };
    while start.elapsed() < spec.deadline {
        if let Some(status) = child.try_wait()? {
            settle();
            return Ok(End::Exited(status));
        }
        if cancelled() {
            platform::kill_tree(child)?;
            return Ok(End::Cancelled);
        }
        thread::sleep(POLL);
    }
    platform::kill_tree(child)?;
    settle();
    Ok(End::TimedOut)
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
        handle
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("output reader thread panicked")))
    } else {
        Ok((Vec::new(), true))
    }
}

/// args·env·출력은 남기지 않는다(키·개인정보). program 은 파일 이름만.
/// 모두 DEBUG 추적이다: 실패 기록은 호출자 종단(`run finished`·status 행 WARN)이 한 번 남긴다(baseline D6-1).
fn log_result(spec: &ExecSpec, result: &ExecResult, elapsed: Duration) {
    let program = spec.program.file_name().unwrap_or_default();
    let ms = elapsed.as_millis();
    match result {
        ExecResult::Ran(o) if o.timed_out => {
            log::debug!(target: "ai", "cli deadline exceeded, process tree killed program={program:?} exit=None elapsed_ms={ms} timed_out=true");
        }
        ExecResult::Ran(o) => {
            let exit = o.out.code;
            log::debug!(target: "ai", "cli finished program={program:?} exit={exit:?} elapsed_ms={ms} timed_out=false");
        }
        ExecResult::Cancelled => {
            log::debug!(target: "ai", "cli cancelled, process tree killed program={program:?} elapsed_ms={ms}");
        }
        ExecResult::NotFound => {
            log::debug!(target: "ai", "cli not found program={program:?} elapsed_ms={ms}");
        }
        ExecResult::Failed(e) => {
            log::debug!(target: "ai", "cli spawn or wait failed program={program:?} elapsed_ms={ms} error={e}");
        }
    }
}

#[cfg(test)]
#[path = "exec_tests.rs"]
mod tests;
