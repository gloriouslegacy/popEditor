// ai status: 제공자 3행 상태를 병렬로 확인(행당 마감 10초)하고 메모리에 보관한다(spec F2, baseline 캐시 예외 ①).
// 상태 확인은 키 없이 실행한다(env_set 비움, exec 가 알려진 키 env 를 모두 지움) — 로그인 칸이 계정 상태를 보이게.
use super::exec::{self, ExecResult, ExecSpec};
use super::provider::{Login, Plan, Provider, MAX_STATUS_OUTPUT};
use super::workdir::WorkDir;
use super::{discover, PROVIDERS};
use chrono::Utc;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// 행당 마감(`--version` + 상태 명령 합계, spec F2).
/// 행당 최악 시간은 10초 + exec 의 KILL_GRACE(마감 초과 kill 뒤 출력 파이프 대기)다.
const ROW_DEADLINE: Duration = Duration::from_secs(10);
/// 마지막 확인이 끝난 뒤 이 간격 안의 `refresh` 는 CLI 를 띄우지 않고 캐시를 돌려준다(연타로 CLI 폭주 방지).
const MIN_RECHECK: Duration = Duration::from_secs(3);
const VERSION_ARGS: &[&str] = &["--version"];

/// 명령 이름 → 실행 파일. 실제는 `discover::locate`, 테스트는 폴더를 주입한 `discover::find`.
type Locate = dyn Fn(&str) -> Option<PathBuf> + Sync;

/// 한 행의 (설치, 로그인, 계정).
type Probe = (bool, Login, Plan);
const NOT_INSTALLED: Probe = (false, Login::LoggedOut, Plan::Unknown);
const CHECK_FAILED: Probe = (true, Login::CheckFailed, Plan::Unknown);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusRow {
    pub id: &'static str,
    pub installed: bool,
    /// 미설치면 `LoggedOut`(점 색·사용 가능 판단은 `installed` 를 먼저 본다).
    pub login: Login,
    pub plan: Plan,
    pub image_input: bool,
}

/// 상태 캐시: 시작 때·다시 확인 때만 `refresh`(baseline 캐시 예외 ①). 동시에 불러도 확인은 한 번만 돈다.
pub(crate) struct StatusCache {
    state: Mutex<Flight>,
    done: Condvar,
    check: Box<dyn Fn() -> Vec<StatusRow> + Send + Sync>,
    min_recheck: Duration,
}

#[derive(Default)]
struct Flight {
    /// None = 첫 확인이 아직 안 끝남(배지 확인 중).
    rows: Option<Vec<StatusRow>>,
    running: bool,
    /// 끝난 확인 수. 기다리는 쪽이 자기가 본 확인이 끝났는지 가린다.
    finished: u64,
    /// 마지막 확인이 끝난 시각(패닉 포함).
    last_done: Option<Instant>,
}

impl StatusCache {
    pub(crate) fn new() -> Self {
        Self::with_check(MIN_RECHECK, || check_all(&discover::locate, ROW_DEADLINE))
    }

    fn with_check(
        min_recheck: Duration,
        check: impl Fn() -> Vec<StatusRow> + Send + Sync + 'static,
    ) -> Self {
        Self {
            state: Mutex::default(),
            done: Condvar::new(),
            check: Box::new(check),
            min_recheck,
        }
    }

    /// 마지막 확인 결과. 첫 확인이 끝나기 전이면 None.
    pub(crate) fn snapshot(&self) -> Option<Vec<StatusRow>> {
        self.lock().rows.clone()
    }

    /// 다시 확인한다. 이미 도는 확인이 있으면 CLI 를 또 띄우지 않고 그 결과를 기다려 돌려준다.
    /// 마지막 확인 완료 후 `min_recheck` 안이면 캐시를 돌려준다(첫 확인은 항상 실행).
    pub(crate) fn refresh(&self) -> Vec<StatusRow> {
        let state = self.lock();
        if state.running {
            let seen = state.finished;
            let state = self
                .done
                .wait_while(state, |s| s.finished == seen)
                .unwrap_or_else(PoisonError::into_inner);
            // 첫 확인 중 리더가 패닉하면 결과가 없다 → 전부 확인 실패.
            return state.rows.clone().unwrap_or_else(all_check_failed);
        }
        let recent = state
            .last_done
            .is_some_and(|t| t.elapsed() < self.min_recheck);
        if let (true, Some(rows)) = (recent, &state.rows) {
            return rows.clone();
        }
        self.run_check(state)
    }

    /// 캐시도, 이미 도는 확인의 결과도 쓰지 않고 새로 확인한다(로그아웃 전에 시작된 확인은 옛 상태를 볼 수 있다).
    /// 도는 확인이 있으면 끝나길 기다린다(겹쳐 돌면 늦게 끝난 옛 결과가 새 결과를 덮는다).
    pub(crate) fn refresh_now(&self) -> Vec<StatusRow> {
        let state = self
            .done
            .wait_while(self.lock(), |s| s.running)
            .unwrap_or_else(PoisonError::into_inner);
        self.run_check(state)
    }

    fn run_check(&self, mut state: MutexGuard<'_, Flight>) -> Vec<StatusRow> {
        state.running = true;
        drop(state);
        let _landing = Landing(self);
        let rows = (self.check)();
        self.lock().rows = Some(rows.clone());
        rows
    }

    fn lock(&self) -> MutexGuard<'_, Flight> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 확인이 끝나거나 패닉해도 running 을 풀고 기다리는 쪽을 깨운다(영원히 기다리지 않게).
struct Landing<'a>(&'a StatusCache);

impl Drop for Landing<'_> {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        state.running = false;
        state.finished += 1;
        state.last_done = Some(Instant::now());
        self.0.done.notify_all();
    }
}

/// 제공자마다 스레드 하나로 동시에 확인한다. 결과는 기능 표 순서.
fn check_all(locate: &Locate, deadline: Duration) -> Vec<StatusRow> {
    let work = WorkDir::create();
    if let Err(e) = &work {
        log::warn!(target: "ai", "status work dir create failed, installed rows become check failed error={e}");
    }
    let cwd = work.as_ref().ok().map(WorkDir::path);
    std::thread::scope(|s| {
        let handles: Vec<_> = PROVIDERS
            .iter()
            .map(|&p| s.spawn(move || check_row(p, locate, cwd, deadline)))
            .collect();
        // 행 스레드 패닉은 그 행만 확인 실패로 바꾼다(다른 행·check 전체는 계속).
        handles
            .into_iter()
            .zip(PROVIDERS.iter())
            .map(|(h, &p)| {
                h.join().unwrap_or_else(|_| {
                    log::warn!(target: "ai", "status row thread panicked provider={} class=panic", p.spec().id);
                    row(p, CHECK_FAILED)
                })
            })
            .collect()
    })
}

/// 전 행 확인 실패. 설치 여부는 알 수 없지만 CHECK_FAILED 처럼 설치됨으로 둔다(빨강, 미설치 회색으로 숨기지 않게).
fn all_check_failed() -> Vec<StatusRow> {
    PROVIDERS.iter().map(|&p| row(p, CHECK_FAILED)).collect()
}

fn row(p: &dyn Provider, (installed, login, plan): Probe) -> StatusRow {
    let spec = p.spec();
    StatusRow {
        id: spec.id,
        installed,
        login,
        plan,
        image_input: spec.image_input,
    }
}

fn check_row(
    p: &dyn Provider,
    locate: &Locate,
    cwd: Option<&Path>,
    deadline: Duration,
) -> StatusRow {
    let start = Instant::now();
    let probed = match locate(p.spec().command) {
        None => Ok(NOT_INSTALLED),
        Some(program) => probe(p, program, cwd, start + deadline),
    };
    let ms = start.elapsed().as_millis();
    // 확인 실패는 오류를 돌려줄 곳이 없어 여기서 WARN+사유 한 줄(D6-1 1-3(a)), exec 줄은 DEBUG 추적뿐이다. 작업 폴더 없음은 check_all 의 WARN 이 원인을 남겨 DEBUG.
    match probed {
        Ok(probed) => {
            let r = row(p, probed);
            log::info!(target: "ai", "status row provider={} installed={} login={:?} elapsed_ms={ms}", r.id, r.installed, r.login);
            r
        }
        Err(why) => {
            log::log!(target: "ai", if cwd.is_none() { log::Level::Debug } else { log::Level::Warn }, "status row check failed provider={} {why} elapsed_ms={ms}", p.spec().id);
            row(p, CHECK_FAILED)
        }
    }
}

/// 확인 실패 사유(키·출력 원문·경로 없음).
fn why(step: &str, r: &ExecResult) -> String {
    match r {
        ExecResult::Ran(o) => format!(
            "step={step} timed_out={} truncated={} exit={:?}",
            o.timed_out, o.truncated, o.out.code
        ),
        ExecResult::Failed(e) => format!("step={step} class=failed error_kind={:?}", e.kind()),
        _ => format!("step={step} class=unexpected"),
    }
}

/// `--version` 이 0 으로 끝나야 상태 명령을 실행한다. 둘 다 `end` 까지 남은 시간만 쓴다.
/// spawn NotFound → 미설치, 마감 초과·잘림·실패 종료·실행 실패·해석 불가 → 확인 실패(Err 사유).
fn probe(
    p: &dyn Provider,
    program: PathBuf,
    cwd: Option<&Path>,
    end: Instant,
) -> Result<Probe, String> {
    let Some(cwd) = cwd else {
        return Err("class=no_work_dir".into());
    };
    let mut spec = ExecSpec {
        program,
        args: VERSION_ARGS.iter().map(OsString::from).collect(),
        stdin: None,
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: cwd.to_path_buf(),
        deadline: end.saturating_duration_since(Instant::now()),
        max_output: MAX_STATUS_OUTPUT,
        cancel: None,
    };
    match exec::run(&spec) {
        ExecResult::NotFound => return Ok(NOT_INSTALLED),
        ExecResult::Ran(o) if !o.timed_out && o.out.code == Some(0) => {}
        other => return Err(why("version", &other)),
    }
    spec.args = p.status_args().iter().map(OsString::from).collect();
    spec.deadline = end.saturating_duration_since(Instant::now());
    match exec::run(&spec) {
        ExecResult::NotFound => Ok(NOT_INSTALLED),
        ExecResult::Ran(o) if !o.timed_out && !o.truncated => {
            match p.parse_status(&o.out, Utc::now()) {
                (Login::CheckFailed, _) => Err(format!(
                    "step=status class=unrecognized exit={:?}",
                    o.out.code
                )),
                (login, plan) => Ok((true, login, plan)),
            }
        }
        other => Err(why("status", &other)),
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
