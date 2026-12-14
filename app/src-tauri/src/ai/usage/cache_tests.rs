use super::*;
use crate::ai::discover;
use crate::ai::exec::{self, ExecResult, ExecSpec};
use crate::ai::fake_cli::{tree, write};
use crate::ai::usage::WindowKind;
use chrono::TimeZone;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicI64, AtomicUsize};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::{self, JoinHandle};

const MIN: i64 = 60;
const HOUR: i64 = 3600;
const LONG: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Clock {
    secs: AtomicI64,
    reads: AtomicUsize,
}

impl Clock {
    fn advance(&self, secs: i64) {
        self.secs.fetch_add(secs, Ordering::SeqCst);
    }

    /// `get` 은 잠근 채 시계를 읽고 바로 기다리므로, 읽은 수로 요청이 합류했는지 안다.
    fn wait_reads(&self, n: usize) {
        until(|| self.reads.load(Ordering::SeqCst) >= n);
    }
}

fn until(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < LONG, "condition not met");
        thread::sleep(Duration::from_millis(1));
    }
}

fn at(secs: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(1_900_000_000 + secs, 0).unwrap()
}

fn cache(sources: Vec<Source>) -> (Arc<UsageCache>, Arc<Clock>) {
    let clock = Arc::new(Clock::default());
    let c = Arc::clone(&clock);
    let now = move || {
        c.reads.fetch_add(1, Ordering::SeqCst);
        at(c.secs.load(Ordering::SeqCst))
    };
    (Arc::new(UsageCache::with(sources, now)), clock)
}

fn window(kind: WindowKind, used_percent: f64, resets_at: Option<i64>) -> UsageWindow {
    UsageWindow {
        kind,
        used_percent,
        resets_at: resets_at.map(at),
    }
}

fn ok(used_percent: f64) -> Fetched {
    Ok(vec![window(WindowKind::Weekly, used_percent, None)])
}

fn percents(usage: &Usage) -> Vec<f64> {
    usage.windows.iter().map(|w| w.used_percent).collect()
}

/// 정해 둔 결과를 차례로 내는 연결 하나. 정해 두지 않은 조회가 일어나면 패닉으로 테스트가 실패한다.
struct Scripted {
    cache: Arc<UsageCache>,
    clock: Arc<Clock>,
    next: Arc<Mutex<VecDeque<Fetched>>>,
}

impl Scripted {
    fn new() -> Self {
        let next = Arc::new(Mutex::new(VecDeque::new()));
        let queue = Arc::clone(&next);
        let fetch = move |_| {
            let planned: Option<Fetched> = queue.lock().unwrap().pop_front();
            planned.expect("unexpected fetch")
        };
        let (cache, clock) = cache(vec![("claude", Box::new(fetch))]);
        Self { cache, clock, next }
    }

    fn fetches(&self, force: bool, result: Fetched) -> Usage {
        self.next.lock().unwrap().push_back(result);
        let usage = self.cache.get("claude", force).expect("known");
        assert!(self.next.lock().unwrap().is_empty(), "no fetch happened");
        usage
    }

    fn rests(&self, force: bool) -> Usage {
        self.cache.get("claude", force).expect("known")
    }

    /// 자동 조회가 `secs` 초 전에는 쉬고 그때 다시 조회해 `result` 를 얻는다.
    fn rests_for(&self, secs: i64, result: Fetched) -> Usage {
        self.clock.advance(secs - 1);
        self.rests(false);
        self.clock.advance(1);
        self.fetches(false, result)
    }
}

/// 조회마다 테스트로 넘어와 답을 기다린다. 답 없이 버리면 조회가 패닉한다.
struct Call {
    conn: &'static str,
    cancel: Arc<AtomicBool>,
    reply: Sender<Fetched>,
}

fn gated(ids: &[&'static str]) -> (Arc<UsageCache>, Arc<Clock>, Receiver<Call>) {
    let (tx, calls) = channel();
    let source = |&conn: &&'static str| -> Source {
        let tx = Mutex::new(tx.clone());
        let fetch = move |cancel| {
            let (reply, answer) = channel();
            let call = Call {
                conn,
                cancel,
                reply,
            };
            tx.lock().unwrap().send(call).expect("test is listening");
            answer.recv().expect("injected fetch panic")
        };
        (conn, Box::new(fetch))
    };
    let (cache, clock) = cache(ids.iter().map(source).collect());
    (cache, clock, calls)
}

fn ask(cache: &Arc<UsageCache>, id: &'static str, force: bool) -> JoinHandle<Usage> {
    let cache = Arc::clone(cache);
    thread::spawn(move || cache.get(id, force).expect("known"))
}

#[test]
fn auto_keeps_a_success_for_five_minutes() {
    let s = Scripted::new();
    let first = s.fetches(false, ok(10.0));
    let expected = Usage {
        windows: ok(10.0).unwrap(),
        fetched_at: Some(at(0)),
        failure: None,
    };
    assert_eq!(first, expected);
    let next = s.rests_for(5 * MIN, ok(20.0));
    assert_eq!(
        (percents(&next), next.fetched_at),
        (vec![20.0], Some(at(5 * MIN)))
    );
}

/// T13.7 두 배 대기.
#[test]
fn failures_double_the_rest_up_to_fifteen_minutes_and_success_resets_it() {
    let s = Scripted::new();
    s.fetches(false, Err(Failure::Timeout));
    for secs in [30, 60, 120, 240, 480, 900] {
        s.rests_for(secs, Err(Failure::Timeout));
    }
    s.rests_for(900, ok(10.0));
    s.rests_for(5 * MIN, Err(Failure::Unreadable));
    s.rests_for(30, ok(10.0));
}

/// T13.7 옛 값 30분·24시간.
#[test]
fn old_value_is_kept_thirty_minutes_or_a_day_by_failure_kind() {
    let cases = [
        (Failure::Timeout, 30 * MIN),
        (Failure::RateLimited(None), 24 * HOUR),
        (Failure::Unauthorized, 24 * HOUR),
    ];
    for (failure, keep) in cases {
        let s = Scripted::new();
        s.fetches(true, ok(92.0));
        s.clock.advance(keep);
        let old = s.fetches(true, Err(failure));
        let got = (percents(&old), old.fetched_at, old.failure);
        assert_eq!(got, (vec![92.0], Some(at(0)), Some(failure)));

        s.clock.advance(1);
        let expected = Usage {
            windows: Vec::new(),
            fetched_at: None,
            failure: Some(failure),
        };
        assert_eq!(s.rests(true), expected);
    }
}

/// T13.7 초기화 지난 창.
#[test]
fn window_past_its_reset_is_hidden_even_without_a_failure() {
    let s = Scripted::new();
    let windows = vec![
        window(WindowKind::FiveHour, 80.0, Some(60)),
        window(WindowKind::Weekly, 40.0, Some(HOUR)),
        window(WindowKind::ModelWeekly("Nova".into()), 7.0, None),
    ];
    assert_eq!(percents(&s.fetches(false, Ok(windows))), [80.0, 40.0, 7.0]);
    s.clock.advance(59);
    assert_eq!(percents(&s.rests(false)), [80.0, 40.0, 7.0]);
    s.clock.advance(1);
    assert_eq!(percents(&s.rests(false)), [40.0, 7.0]);
    let failed = s.fetches(true, Err(Failure::RateLimited(None)));
    assert_eq!(percents(&failed), [40.0, 7.0]);
    s.clock.advance(HOUR);
    let later = s.fetches(true, Err(Failure::RateLimited(None)));
    assert_eq!(percents(&later), [7.0]);
}

/// T13.13: 쉬는 시간·상한, 직접 새로고침은 바로 조회.
#[test]
fn rate_limit_rests_for_retry_after_and_force_ignores_it() {
    let s = Scripted::new();
    s.fetches(false, Err(Failure::RateLimited(None)));
    s.rests_for(5 * MIN, Err(Failure::RateLimited(Some(120))));
    s.rests_for(120, Err(Failure::RateLimited(Some(u64::MAX))));
    s.rests_for(HOUR, Err(Failure::RateLimited(Some(0))));
    s.rests_for(3, Err(Failure::RateLimited(Some(600))));
    s.clock.advance(3);
    s.rests(false);
    s.fetches(true, ok(10.0));
}

#[test]
fn unauthorized_rests_until_resume_force_or_invalidate() {
    let wake: [fn(&Scripted) -> bool; 3] = [
        |s| {
            s.cache.resume("claude");
            false
        },
        |_| true,
        |s| {
            s.cache.invalidate("claude");
            false
        },
    ];
    let s = Scripted::new();
    s.fetches(false, Err(Failure::Unauthorized));
    for wake in wake {
        s.clock.advance(48 * HOUR);
        assert_eq!(s.rests(false).failure, Some(Failure::Unauthorized));
        let force = wake(&s);
        s.fetches(force, Err(Failure::Unauthorized));
    }
}

#[test]
fn resume_only_ends_an_unauthorized_rest() {
    let s = Scripted::new();
    s.fetches(false, Err(Failure::RateLimited(None)));
    s.cache.resume("claude");
    s.rests_for(5 * MIN, ok(10.0));
}

/// 토큰이 갱신되기 전에 시작한 조회가 `resume` 뒤에 401 로 끝나도 쉬지 않고 한 번 더 조회한다.
#[test]
fn resume_during_a_fetch_is_not_lost() {
    let (cache, _, calls) = gated(&["codex"]);
    let asked = ask(&cache, "codex", false);
    let old = calls.recv_timeout(LONG).expect("first fetch");
    cache.resume("codex");
    old.reply.send(Err(Failure::Unauthorized)).unwrap();
    let new = calls.recv_timeout(LONG).expect("second fetch");
    new.reply.send(ok(10.0)).unwrap();
    assert_eq!(percents(&asked.join().unwrap()), [10.0]);
}

/// T13.6 연타.
#[test]
fn force_within_three_seconds_returns_the_kept_value() {
    let s = Scripted::new();
    let first = s.fetches(true, ok(10.0));
    s.clock.advance(2);
    assert_eq!(s.rests(true), first);
    s.clock.advance(1);
    let failed = s.fetches(true, Err(Failure::Timeout));
    s.clock.advance(2);
    assert_eq!(s.rests(true), failed);
}

#[test]
fn clock_moved_back_does_not_freeze_the_value() {
    let s = Scripted::new();
    s.fetches(false, ok(10.0));
    s.clock.advance(-24 * HOUR);
    let failed = s.fetches(false, Err(Failure::Timeout));
    assert_eq!((percents(&failed), failed.fetched_at), (vec![], None));
}

/// T13.6 동시 1건.
#[test]
fn overlapping_requests_share_one_fetch_and_other_connections_go_on() {
    let (cache, clock, calls) = gated(&["claude", "codex"]);
    let asked: Vec<_> = [false, true, false, true]
        .map(|force| ask(&cache, "claude", force))
        .into();
    let first = calls.recv_timeout(LONG).expect("fetch");
    clock.wait_reads(4);

    let other = ask(&cache, "codex", false);
    let call = calls.recv_timeout(LONG).expect("other fetch");
    assert_eq!((first.conn, call.conn), ("claude", "codex"));
    call.reply.send(ok(5.0)).unwrap();
    assert_eq!(percents(&other.join().unwrap()), [5.0]);

    first.reply.send(ok(10.0)).unwrap();
    for a in asked {
        assert_eq!(percents(&a.join().unwrap()), [10.0]);
    }
    assert!(calls.try_recv().is_err(), "one fetch per connection");
}

/// T13.8: 늦은 결과는 버리고, 새 요청은 옛 조회에 합류하지 않으며, 옛 요청도 새 결과를 받는다.
#[test]
fn invalidated_fetch_is_cancelled_and_its_late_result_is_dropped() {
    let (cache, clock, calls) = gated(&["claude"]);
    let leader = ask(&cache, "claude", false);
    let old = calls.recv_timeout(LONG).expect("old fetch");
    let waiter = ask(&cache, "claude", false);
    clock.wait_reads(2);

    cache.invalidate("claude");
    assert!(old.cancel.load(Ordering::SeqCst));
    let fresh = ask(&cache, "claude", false);
    let new = calls.recv_timeout(LONG).expect("new fetch while old runs");
    assert!(!new.cancel.load(Ordering::SeqCst));

    old.reply.send(ok(99.0)).unwrap();
    new.reply.send(ok(10.0)).unwrap();
    for asked in [leader, waiter, fresh] {
        assert_eq!(percents(&asked.join().unwrap()), [10.0]);
    }
    assert!(calls.try_recv().is_err(), "no third fetch");
}

#[test]
fn invalidate_drops_the_value_and_the_rest() {
    let s = Scripted::new();
    s.fetches(false, ok(99.0));
    s.cache.invalidate("claude");
    let failed = s.fetches(true, Err(Failure::Timeout));
    assert_eq!((percents(&failed), failed.fetched_at), (vec![], None));
}

/// T13.8·T13.12: 끔·로그아웃. `invalidate` 가 바로 앞뒤에 겹쳐도 같다.
#[test]
fn discard_ends_waiting_requests_without_a_new_fetch() {
    let (cache, clock, calls) = gated(&["claude"]);
    let leader = ask(&cache, "claude", false);
    let first = calls.recv_timeout(LONG).expect("first fetch");
    cache.invalidate("claude");
    let waiter = ask(&cache, "claude", false);
    let second = calls.recv_timeout(LONG).expect("second fetch");
    let joined = ask(&cache, "claude", true);
    clock.wait_reads(3);

    cache.discard("claude");
    cache.invalidate("claude");
    let dropped = Usage {
        windows: Vec::new(),
        fetched_at: None,
        failure: Some(Failure::Cancelled),
    };
    until(|| joined.is_finished());
    assert_eq!(joined.join().unwrap(), dropped);
    assert!(second.cancel.load(Ordering::SeqCst));
    first.reply.send(ok(98.0)).unwrap();
    second.reply.send(ok(99.0)).unwrap();
    for asked in [leader, waiter] {
        assert_eq!(asked.join().unwrap(), dropped);
    }
    assert!(calls.try_recv().is_err(), "no new fetch");

    let later = ask(&cache, "claude", false);
    let call = calls.recv_timeout(LONG).expect("later request fetches");
    call.reply.send(ok(10.0)).unwrap();
    assert_eq!(percents(&later.join().unwrap()), [10.0]);
}

#[test]
fn panicking_fetch_frees_waiters_and_counts_as_a_failure() {
    let (cache, clock, calls) = gated(&["claude"]);
    let leader = ask(&cache, "claude", false);
    let call = calls.recv_timeout(LONG).expect("fetch");
    let waiter = ask(&cache, "claude", false);
    clock.wait_reads(2);
    drop(call);

    assert!(leader.join().is_err(), "leader propagates its panic");
    let failure = waiter.join().unwrap().failure;
    assert_eq!(failure, Some(Failure::Exec(io::ErrorKind::Other)));
    clock.advance(30);
    let again = ask(&cache, "claude", false);
    let call = calls.recv_timeout(LONG).expect("fetch after panic");
    call.reply.send(ok(10.0)).unwrap();
    assert_eq!(percents(&again.join().unwrap()), [10.0]);
}

/// 앞서 취소돼 아직 정리 중인 조회까지 기다린다.
#[test]
fn cancel_all_waits_for_fetches_invalidated_earlier() {
    let (cache, _, calls) = gated(&["claude"]);
    let asked = ask(&cache, "claude", false);
    let old = calls.recv_timeout(LONG).expect("fetch");
    cache.invalidate("claude");
    let replied = Arc::new(AtomicBool::new(false));
    let closing = {
        let (cache, replied) = (Arc::clone(&cache), Arc::clone(&replied));
        thread::spawn(move || {
            cache.cancel_all();
            replied.load(Ordering::SeqCst)
        })
    };
    until(|| cache.lock().closed);
    replied.store(true, Ordering::SeqCst);
    old.reply.send(Err(Failure::Cancelled)).unwrap();
    assert!(closing.join().unwrap(), "returned before the fetch ended");
    asked.join().expect("request ends without a new fetch");
    assert!(calls.try_recv().is_err());
}

/// T13.6 앱 종료 뒤 프로세스 0개. 손자 pid 는 /proc 로 본다(`write` 가 Some 인 OS 에만 있음).
#[test]
fn cancel_all_leaves_no_process_and_starts_no_fetch() {
    let pid_dir = std::env::temp_dir().join(format!("popeditor-usage-exit-{}", std::process::id()));
    std::fs::create_dir_all(&pid_dir).expect("create dir");
    let pid_file = pid_dir.join("grandchild.pid");
    let Some(dir) = write("usage-exit", "claude", &tree(&pid_file)) else {
        return;
    };
    let runs = Arc::new(AtomicUsize::new(0));
    let (count, cwd) = (Arc::clone(&runs), dir.clone());
    let program = discover::find("claude", None, std::slice::from_ref(&dir)).expect("fake cli");
    let fetch = move |cancel| {
        count.fetch_add(1, Ordering::SeqCst);
        match exec::run(&tree_spec(&program, &cwd, cancel)) {
            ExecResult::Cancelled => Err(Failure::Cancelled),
            _ => Err(Failure::Unreadable),
        }
    };
    let (cache, _) = cache(vec![("claude", Box::new(fetch))]);
    let asked = ask(&cache, "claude", false);
    until(|| pid_file.is_file());
    let pid = std::fs::read_to_string(&pid_file).expect("pid file");
    let running = alive(pid.trim());

    cache.cancel_all();
    until(|| !alive(pid.trim()));
    let usage = asked.join().expect("request ends");
    let after = cache.get("claude", true).expect("known");
    std::fs::remove_dir_all(&dir).expect("cleanup");
    std::fs::remove_dir_all(&pid_dir).expect("cleanup");

    assert!(running, "grandchild was running before exit");
    assert_eq!((usage.windows.len(), after.windows.len()), (0, 0));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

fn tree_spec(program: &Path, cwd: &Path, cancel: Arc<AtomicBool>) -> ExecSpec {
    ExecSpec {
        program: program.to_path_buf(),
        args: Vec::new(),
        stdin: None,
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: cwd.to_path_buf(),
        deadline: LONG,
        max_output: 1024,
        cancel: Some(cancel),
    }
}

/// 좀비(Z)는 죽은 것으로 본다.
fn alive(pid: &str) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
        !s.rsplit_once(") ")
            .is_some_and(|(_, st)| st.starts_with('Z'))
    })
}

#[test]
fn connection_without_a_source_is_none() {
    let cache = UsageCache::new();
    cache.invalidate("anthropic");
    cache.resume("anthropic");
    assert_eq!(cache.get("anthropic", true), None);
}
