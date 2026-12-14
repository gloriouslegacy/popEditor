use super::*;
use crate::platform;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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
    let dir = std::env::temp_dir().join(format!("popeditor-status-{}-{tag}", std::process::id()));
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

/// T12.15: 로그아웃 전에 시작된 확인이 로그아웃 뒤에 끝나도 그 옛 결과도, 3초 캐시도 돌려주지 않는다.
#[test]
fn refresh_now_ignores_check_started_before_logout() {
    let logged_out = Arc::new(AtomicBool::new(false));
    let checks = Arc::new(AtomicUsize::new(0));
    let (started_tx, started) = std::sync::mpsc::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let gate = Mutex::new((started_tx, released));
    let (seen, count) = (Arc::clone(&logged_out), Arc::clone(&checks));
    let hour = Duration::from_secs(3600);
    let cache = Arc::new(StatusCache::with_check(hour, move || {
        let login = match seen.load(Ordering::SeqCst) {
            true => Login::LoggedOut,
            false => Login::LoggedIn,
        };
        if count.fetch_add(1, Ordering::SeqCst) == 0 {
            let (started, released) = &*gate.lock().unwrap();
            started.send(()).expect("signal start");
            released.recv().expect("released");
        }
        vec![row(PROVIDERS[0], (true, login, Plan::Paid))]
    }));
    let before = {
        let cache = Arc::clone(&cache);
        std::thread::spawn(move || cache.refresh())
    };
    started.recv().expect("old check started");
    logged_out.store(true, Ordering::SeqCst);
    // 아래 refresh_now 가 도는 확인을 만난 뒤에 풀리도록 늦춘다.
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        release.send(()).expect("release old check");
    });
    let after = cache.refresh_now();
    releaser.join().expect("releaser");

    let logins = |rows: &[StatusRow]| rows.iter().map(|r| r.login).collect::<Vec<_>>();
    assert_eq!(
        logins(&before.join().expect("old check")),
        [Login::LoggedIn]
    );
    assert_eq!(logins(&after), [Login::LoggedOut]);
    assert_eq!(cache.snapshot(), Some(after));
    assert_eq!(checks.load(Ordering::SeqCst), 2);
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
