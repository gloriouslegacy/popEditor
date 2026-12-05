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
        let mut state = self.lock();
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
mod tests {
    use super::*;
    use crate::platform;
    use std::sync::{Arc, Barrier};

    const OK: [(&str, &str); 3] = [
        (
            "claude",
            r#"echo '{"loggedIn":true,"subscriptionType":"pro"}'"#,
        ),
        ("codex", "echo 'Logged in using ChatGPT'"),
        ("agy", "echo '{}'"),
    ];
    const LOGGED_IN: [(&str, bool, Login, Plan); 3] = [
        ("claude", true, Login::LoggedIn, Plan::Paid),
        ("codex", true, Login::LoggedIn, Plan::Unknown),
        ("agy", true, Login::LoggedIn, Plan::Unknown),
    ];

    /// 가짜 CLI 폴더. 각 CLI 는 호출마다 `calls.log` 에 "<이름> <첫 인자> <작업 폴더>" 를 덧붙이고,
    /// `--version` 이면 0, 아니면 `status` 본문을 실행한다. sh 를 못 쓰는 OS 면 None(Windows 미수행, 단계 7 .cmd 판).
    fn fake_dir(tag: &str, clis: &[(&str, &str)]) -> Option<PathBuf> {
        if !platform::fake_cli_supported() {
            return None;
        }
        let dir =
            std::env::temp_dir().join(format!("popeditor-status-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create dir");
        let log = dir.join("calls.log");
        for (name, status) in clis {
            let body = format!(
                "echo \"{name} $1 $(pwd)\" >> '{}'\ncase \"$1\" in\n--version) echo 1.0.0 ;;\n*) {status} ;;\nesac",
                log.display()
            );
            platform::write_fake_cli(&dir, name, &body);
        }
        // shortcut: exec::run 은 ETXTBSY 재시도가 없어, 방금 쓴 파일의 fd 가 다른 테스트 스레드의 fork 에 상속된
        // 짧은 틈이 지나길 기다린다. 이 테스트가 간헐 실패하면 exec 에 spawn 주입을 더한다.
        std::thread::sleep(Duration::from_millis(100));
        Some(dir)
    }

    fn locator(dir: &Path) -> impl Fn(&str) -> Option<PathBuf> + Send + Sync + 'static {
        let dirs = [dir.to_path_buf()];
        move |cmd| discover::find(cmd, None, &dirs)
    }

    fn summary(rows: &[StatusRow]) -> Vec<(&str, bool, Login, Plan)> {
        rows.iter()
            .map(|r| (r.id, r.installed, r.login, r.plan))
            .collect()
    }

    fn calls(dir: &Path) -> Vec<String> {
        let text = std::fs::read_to_string(dir.join("calls.log")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn three_rows_logged_in_in_fresh_removed_work_dir() {
        let Some(dir) = fake_dir("ok", &OK) else {
            return;
        };
        let rows = check_all(&locator(&dir), ROW_DEADLINE);
        let log = calls(&dir);
        std::fs::remove_dir_all(&dir).expect("cleanup");

        assert_eq!(summary(&rows), LOGGED_IN);
        let images: Vec<_> = rows.iter().map(|r| r.image_input).collect();
        assert_eq!(images, [true, true, false]);
        assert_eq!(log.len(), 6, "{log:?}");
        let cwds: Vec<_> = log.iter().filter_map(|l| l.splitn(3, ' ').nth(2)).collect();
        let prefix = std::env::temp_dir().join("popeditor-ai-");
        let first = cwds[0];
        assert!(
            first.starts_with(prefix.to_str().expect("utf-8 temp dir")),
            "{first}"
        );
        assert!(cwds.iter().all(|c| *c == first) && !Path::new(first).exists());
    }

    #[test]
    fn hung_cli_fails_only_its_row_within_deadline() {
        let clis = [OK[0], ("codex", "sleep 30"), OK[2]];
        let Some(dir) = fake_dir("hung", &clis) else {
            return;
        };
        let start = Instant::now();
        let rows = check_all(&locator(&dir), Duration::from_secs(1));
        let elapsed = start.elapsed();
        std::fs::remove_dir_all(&dir).expect("cleanup");

        let mut want = LOGGED_IN;
        want[1] = ("codex", true, Login::CheckFailed, Plan::Unknown);
        assert_eq!(summary(&rows), want);
        // 마감 1초 + exec 의 kill 뒤 대기 상한 1초 + 여유.
        assert!(elapsed < Duration::from_secs(3), "took {elapsed:?}");
    }

    #[test]
    fn missing_cli_is_not_installed() {
        let Some(dir) = fake_dir("missing", &OK[..2]) else {
            return;
        };
        let rows = check_all(&locator(&dir), ROW_DEADLINE);
        std::fs::remove_dir_all(&dir).expect("cleanup");

        let mut want = LOGGED_IN;
        want[2] = ("agy", false, Login::LoggedOut, Plan::Unknown);
        assert_eq!(summary(&rows), want);
    }

    #[test]
    fn new_cache_has_no_rows_until_first_check() {
        assert_eq!(StatusCache::new().snapshot(), None);
    }

    #[test]
    fn concurrent_refresh_runs_cli_once() {
        let slow = OK.map(|(name, status)| (name, format!("sleep 1; {status}")));
        let clis: Vec<_> = slow.iter().map(|(n, s)| (*n, s.as_str())).collect();
        let Some(dir) = fake_dir("flight", &clis) else {
            return;
        };
        let locate = locator(&dir);
        let cache = Arc::new(StatusCache::with_check(Duration::ZERO, move || {
            check_all(&locate, ROW_DEADLINE)
        }));
        let before = cache.snapshot();
        let barrier = Arc::new(Barrier::new(2));
        let threads: Vec<_> = (0..2)
            .map(|_| {
                let (cache, barrier) = (Arc::clone(&cache), Arc::clone(&barrier));
                std::thread::spawn(move || {
                    barrier.wait();
                    cache.refresh()
                })
            })
            .collect();
        let results: Vec<_> = threads
            .into_iter()
            .map(|t| t.join().expect("refresh thread"))
            .collect();
        let log = calls(&dir);
        std::fs::remove_dir_all(&dir).expect("cleanup");

        assert_eq!(before, None);
        assert_eq!(log.len(), 6, "{log:?}");
        assert_eq!(summary(&results[0]), LOGGED_IN);
        assert_eq!(results[0], results[1]);
        assert_eq!(cache.snapshot().as_ref(), Some(&results[0]));
    }

    #[test]
    fn refresh_within_min_recheck_returns_cache_without_cli() {
        let Some(dir) = fake_dir("recheck", &OK) else {
            return;
        };
        let cache_of = |gap| {
            let locate = locator(&dir);
            StatusCache::with_check(gap, move || check_all(&locate, ROW_DEADLINE))
        };
        let slow = cache_of(Duration::from_secs(3600));
        let first = slow.refresh();
        let again = slow.refresh();
        let after_gap = calls(&dir).len();
        let fast = cache_of(Duration::ZERO);
        fast.refresh();
        fast.refresh();
        let log = calls(&dir);
        std::fs::remove_dir_all(&dir).expect("cleanup");

        assert_eq!(summary(&first), LOGGED_IN);
        assert_eq!(first, again);
        assert_eq!(after_gap, 6, "first check always runs, second is cached");
        assert_eq!(log.len(), 18, "zero gap reruns every time: {log:?}");
    }

    #[test]
    fn panicking_row_fails_only_that_row() {
        let locate = |cmd: &str| -> Option<PathBuf> {
            assert_ne!(cmd, "codex", "injected row panic");
            None
        };
        let rows = check_all(&locate, ROW_DEADLINE);
        let want = [
            ("claude", false, Login::LoggedOut, Plan::Unknown),
            ("codex", true, Login::CheckFailed, Plan::Unknown),
            ("agy", false, Login::LoggedOut, Plan::Unknown),
        ];
        assert_eq!(summary(&rows), want);
    }

    #[test]
    fn waiter_gets_check_failed_rows_when_first_check_panics() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let cache = Arc::new(StatusCache::with_check(Duration::ZERO, move || {
            tx.lock().expect("tx").send(()).expect("signal start");
            std::thread::sleep(Duration::from_millis(300));
            panic!("injected leader panic");
        }));
        let leader = {
            let cache = Arc::clone(&cache);
            std::thread::spawn(move || cache.refresh())
        };
        rx.recv().expect("leader started");
        let rows = cache.refresh();
        assert!(leader.join().is_err(), "leader propagates its panic");

        let want = PROVIDERS.map(|p| (p.spec().id, true, Login::CheckFailed, Plan::Unknown));
        assert_eq!(summary(&rows), want);
        assert_eq!(cache.snapshot(), None);
    }
}
