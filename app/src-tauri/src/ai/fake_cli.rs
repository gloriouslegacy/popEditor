// ai 가짜 CLI(테스트 전용, s4-structure §4): 시나리오별 sh 본문과 호출 기록. Windows `.cmd` 판은 단계 7.
use super::discover;
use super::http::run::Route;
use super::run::{run_with, Http, RunError, RunInput};
use crate::platform;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) use super::exec::cleared_envs;
// ai::http 는 ai 밖에 비공개라 다른 모듈의 종단 테스트는 가짜 HTTP 서버도 여기서 쓴다.
pub(crate) use super::http::fake_server::{run_at, FakeServer, Step};

/// 정해진 봉투를 stdout 에 쓰고 종료 0.
pub(crate) fn ok(stdout: &str) -> String {
    format!("printf '%s' {}", quote(stdout))
}

/// 문구 고정본을 stderr 에 쓰고 `code` 로 종료.
pub(crate) fn fail(code: i32, stderr: &str) -> String {
    format!("printf '%s\\n' {} >&2\nexit {code}", quote(stderr))
}

/// 마감을 넘기게 `secs` 초 잔다.
pub(super) fn slow(secs: u32) -> String {
    format!("sleep {secs}")
}

/// 손자 `sleep 600` 을 띄워 pid 를 `pid_file` 에 쓰고(임시 이름 뒤 mv) 손자를 기다린다.
pub(crate) fn tree(pid_file: &Path) -> String {
    let f = quote(&pid_file.display().to_string());
    format!("sleep 600 &\necho $! > {f}.tmp\nmv {f}.tmp {f}\nwait")
}

/// 폴더 `popeditor-run-<pid>-<tag>` 에 가짜 CLI `name` 을 쓰고 폴더를 돌려준다. 모든 시나리오는 `action` 전에
/// `argv.log`(인자 한 줄씩)·`env.log`(exec 가 늘 지우는 env 중 남은 것만 `이름=값`, 그 밖 env 는 적지 않음)·
/// `cwd.log`(작업 폴더 목록)·`stdin.log` 를 남긴다. sh 를 못 쓰는 OS 면 None(Windows 미수행, 단계 7 .cmd 판).
pub(crate) fn write(tag: &str, name: &str, action: &str) -> Option<PathBuf> {
    if !platform::fake_cli_supported() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("popeditor-run-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create dir");
    let log = |f: &str| quote(&dir.join(f).display().to_string());
    let left: String = cleared_envs()
        .map(|n| format!("[ -n \"${{{n}+x}}\" ] && printf '%s=%s\\n' {n} \"${n}\"; "))
        .collect();
    let body = format!(
        "printf '%s\\n' \"$@\" > {argv}\n\
         {{ {left}}} > {env}\n\
         ls > {cwd}\ncat > {stdin}\n{action}",
        argv = log("argv.log"),
        env = log("env.log"),
        cwd = log("cwd.log"),
        stdin = log("stdin.log"),
    );
    platform::write_fake_cli(&dir, name, &body);
    // shortcut: exec::run 은 ETXTBSY 재시도가 없어 방금 쓴 파일의 fd 가 다른 테스트 스레드의 fork 에 상속된
    // 짧은 틈을 기다린다(status.rs 와 같은 한계), 간헐 실패하면 exec 에 spawn 주입을 더한다.
    std::thread::sleep(Duration::from_millis(100));
    Some(dir)
}

/// `run::run` 과 같은 실행이되 폴더 `dir` 의 가짜 CLI 만 찾고 저장된 키는 없다(다른 모듈 테스트용, 실제 CLI·키링 안 씀).
pub(crate) fn run_in(dir: &Path, input: &RunInput) -> Result<String, RunError> {
    let dirs = [dir.to_path_buf()];
    let http = Http {
        key: |_| Ok(None),
        route: Route::PROD,
    };
    run_with(input, &|cmd| discover::find(cmd, None, &dirs), &http)
}

/// 기록 파일 내용(없으면 빈 문자열).
pub(super) fn record(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap_or_default()
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}
