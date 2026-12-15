// Codex 조회 테스트(cache_tests.rs 의 하위 모듈): T13.3 토큰·app-server·숨김, T13.6 CLI 미룸, T13.8 계정 바뀜.
use super::*;
use crate::ai::usage::codex::CodexUsage;

type CodexFetched = Result<CodexUsage, Failure>;
/// 토큰 조회 한 번: 계정 지문과 결과.
type Token = (Option<u64>, CodexFetched);

fn read(used_percent: f64) -> CodexFetched {
    let windows = ok(used_percent).expect("ok").windows;
    let plan = Some("plus".into());
    Ok(CodexUsage::Read { windows, plan })
}

fn lookups(sources: Vec<Lookup>) -> (UsageCache, Arc<Clock>) {
    let clock = Arc::new(Clock::default());
    let c = Arc::clone(&clock);
    let now = move || at(c.secs.load(Ordering::SeqCst));
    (UsageCache::lookups(sources, now), clock)
}

/// 토큰 조회·app-server 조회가 정해 둔 결과를 차례로 내는 Codex 연결. 정해 두지 않은 조회는 패닉한다.
struct Codex {
    cache: UsageCache,
    clock: Arc<Clock>,
    tokens: Arc<Mutex<VecDeque<Token>>>,
    servers: Arc<Mutex<VecDeque<CodexFetched>>>,
    /// app-server 를 띄운 수.
    spawned: Arc<AtomicUsize>,
}

impl Codex {
    fn new() -> Self {
        let tokens = Arc::new(Mutex::new(VecDeque::new()));
        let servers = Arc::new(Mutex::new(VecDeque::new()));
        let spawned = Arc::new(AtomicUsize::new(0));
        let (t, s, n) = (
            Arc::clone(&tokens),
            Arc::clone(&servers),
            Arc::clone(&spawned),
        );
        let fetch = move |ask: &Ask| {
            let token = |_| {
                t.lock()
                    .unwrap()
                    .pop_front()
                    .expect("unexpected token fetch")
            };
            let server = |_| {
                n.fetch_add(1, Ordering::SeqCst);
                s.lock()
                    .unwrap()
                    .pop_front()
                    .expect("unexpected app-server run")
            };
            sources::codex_with(ask, token, server)
        };
        let (cache, clock) = lookups(vec![("codex", Box::new(fetch))]);
        Self {
            cache,
            clock,
            tokens,
            servers,
            spawned,
        }
    }

    /// 직접 새로고침 한 번. 토큰 조회는 꼭 일어나야 한다.
    fn ask(&self, cli: bool, token: Token, server: Option<CodexFetched>) -> (Usage, bool) {
        self.tokens.lock().unwrap().push_back(token);
        self.servers.lock().unwrap().extend(server);
        let got = self.cache.get_with("codex", true, cli).expect("known");
        assert!(self.tokens.lock().unwrap().is_empty(), "no token fetch");
        got
    }

    fn spawned(&self) -> usize {
        self.spawned.load(Ordering::SeqCst)
    }
}

/// T13.3 토큰 조회 값.
#[test]
fn t13_3_token_reading_is_the_value_without_the_app_server() {
    let c = Codex::new();
    let (usage, deferred) = c.ask(true, (None, read(40.0)), None);
    let shown = (percents(&usage), usage.plan.as_deref(), usage.hidden);
    assert_eq!(shown, (vec![40.0], Some("plus"), false));
    assert_eq!((deferred, c.spawned()), (false, 0));
}

/// T13.3 profile·다른 서버 주소·토큰 없음 → app-server. 그 실패는 옛 값을 둔다.
#[test]
fn t13_3_needs_app_server_reads_through_the_app_server() {
    let c = Codex::new();
    let needs = || (None, Ok(CodexUsage::NeedsAppServer));
    let (usage, _) = c.ask(true, needs(), Some(read(70.0)));
    assert_eq!((percents(&usage), c.spawned()), (vec![70.0], 1));
    c.clock.advance(3);
    let (failed, _) = c.ask(true, needs(), Some(Err(Failure::Timeout)));
    assert_eq!(
        (percents(&failed), failed.failure),
        (vec![70.0], Some(Failure::Timeout))
    );
    assert_eq!(c.spawned(), 2);
}

/// T13.3 API 키 로그인은 숨김: 창·오류 없는 성공이고 앞 값도 보이지 않는다.
#[test]
fn t13_3_api_key_login_is_hidden_without_windows_or_failure() {
    let c = Codex::new();
    c.ask(true, (None, read(40.0)), None);
    c.clock.advance(3);
    let (hidden, _) = c.ask(true, (None, Ok(CodexUsage::NotSubscription)), None);
    let expected = Usage {
        windows: Vec::new(),
        plan: None,
        fetched_at: Some(at(3)),
        failure: None,
        hidden: true,
    };
    assert_eq!((hidden, c.spawned()), (expected, 0));
    c.clock.advance(3);
    let (back, _) = c.ask(true, (None, read(10.0)), None);
    assert_eq!((percents(&back), back.hidden), (vec![10.0], false));
}

/// T13.6: 생성·로그인 중에도 토큰 조회는 바로 하고, app-server 는 띄우지 않고 보관 값을 둔 채 미룬다.
#[test]
fn t13_6_cli_busy_reads_tokens_but_defers_the_app_server() {
    let c = Codex::new();
    let (first, deferred) = c.ask(false, (None, read(40.0)), None);
    assert_eq!((percents(&first), deferred), (vec![40.0], false));
    c.clock.advance(3);
    let needs = || (None, Ok(CodexUsage::NeedsAppServer));
    assert_eq!(c.ask(false, needs(), None), (first, true));
    assert_eq!(c.spawned(), 0);
    // 미룬 조회는 결과로 남지 않아 같은 때에 CLI 가 풀리면 최소 간격 없이 바로 띄운다.
    let (usage, deferred) = c.ask(true, needs(), Some(read(70.0)));
    assert_eq!(
        (percents(&usage), deferred, c.spawned()),
        (vec![70.0], false, 1)
    );
}

/// T13.6: 생성·로그인 중에는 Claude CLI 를 띄우지 않고 보관 값을 둔 채 미룬다.
#[test]
fn t13_6_cli_busy_defers_claude_without_running_it() {
    let runs = Arc::new(AtomicUsize::new(0));
    let n = Arc::clone(&runs);
    let fetch = sources::cli(move |_| {
        n.fetch_add(1, Ordering::SeqCst);
        ok(30.0)
    });
    let (cache, clock) = lookups(vec![("claude", fetch)]);
    let (first, _) = cache.get_with("claude", true, true).expect("known");
    clock.advance(3);
    assert_eq!(cache.get_with("claude", true, false), Some((first, true)));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    let (_, deferred) = cache.get_with("claude", true, true).expect("known");
    assert_eq!((deferred, runs.load(Ordering::SeqCst)), (false, 2));
}

/// T13.8: 토큰 조회 도중 값을 버리고 그 조회가 app-server 로 미뤄져도 미룸이 아니라 취소로 끝난다.
#[test]
fn t13_8_discard_during_a_deferred_token_read_is_cancelled() {
    let slot = Arc::new(std::sync::OnceLock::<std::sync::Weak<UsageCache>>::new());
    let s = Arc::clone(&slot);
    let fetch = move |ask: &Ask| {
        let token = |_| {
            let cache = s.get().and_then(std::sync::Weak::upgrade).expect("cache");
            cache.discard("codex");
            (None, Ok(CodexUsage::NeedsAppServer))
        };
        sources::codex_with(ask, token, |_| panic!("unexpected app-server run"))
    };
    let cache = Arc::new(lookups(vec![("codex", Box::new(fetch))]).0);
    slot.set(Arc::downgrade(&cache)).expect("empty slot");
    let (usage, deferred) = cache.get_with("codex", true, false).expect("known");
    assert_eq!((usage.failure, deferred), (Some(Failure::Cancelled), false));
}

/// T13.8: 토큰 파일의 계정이 바뀌면 조회가 실패해도 앞 값을 버린다.
#[test]
fn t13_8_other_account_drops_the_old_value_on_failure_or_success() {
    let c = Codex::new();
    c.ask(true, (Some(1), read(40.0)), None);
    c.clock.advance(3);
    let (failed, _) = c.ask(true, (Some(2), Err(Failure::Timeout)), None);
    let shown = (percents(&failed), failed.plan, failed.fetched_at);
    assert_eq!(shown, (vec![], None, None));

    c.clock.advance(3);
    c.ask(true, (Some(2), read(40.0)), None);
    c.clock.advance(3);
    let needs = (Some(3), Ok(CodexUsage::NeedsAppServer));
    let (other, _) = c.ask(true, needs, Some(read(10.0)));
    assert_eq!(
        (percents(&other), other.fetched_at),
        (vec![10.0], Some(at(9)))
    );
}

/// 같은 계정이거나 앞·새 조회 모두 계정을 모르면 실패해도 옛 값을 둔다.
#[test]
fn t13_8_same_or_unknown_account_keeps_the_old_value() {
    for account in [Some(1), None] {
        let c = Codex::new();
        c.ask(true, (account, read(40.0)), None);
        c.clock.advance(3);
        let (failed, _) = c.ask(true, (account, Err(Failure::Timeout)), None);
        assert_eq!(percents(&failed), [40.0], "{account:?}");
    }
}

/// T13.8: 앞 조회는 계정을 알았는데 새 조회가 계정을 모르면(auth.json 없음·깨짐) 앞 값을 버린다.
#[test]
fn t13_8_unknown_account_after_a_known_one_drops_the_old_value() {
    let c = Codex::new();
    c.ask(true, (Some(1), read(40.0)), None);
    for failure in [Failure::File(io::ErrorKind::NotFound), Failure::Unreadable] {
        c.clock.advance(3);
        let (failed, _) = c.ask(true, (None, Err(failure)), None);
        let shown = (percents(&failed), failed.fetched_at, failed.failure);
        assert_eq!(shown, (vec![], None, Some(failure)));
    }
}

/// T13.8: CLI 를 못 띄워 미룬 조회도 계정이 바뀌었으면 앞 값을 버린다(app-server 는 띄우지 않음).
#[test]
fn t13_8_other_account_drops_the_old_value_when_deferred() {
    let c = Codex::new();
    c.ask(true, (Some(1), read(40.0)), None);
    c.clock.advance(3);
    let (usage, deferred) = c.ask(false, (Some(2), Ok(CodexUsage::NeedsAppServer)), None);
    let shown = (percents(&usage), usage.fetched_at, deferred, c.spawned());
    assert_eq!(shown, (vec![], None, true, 0));
}

/// 보관 값만 물어 실제 토큰 파일·CLI 를 쓰지 않는다.
#[test]
fn app_cache_has_codex() {
    assert!(UsageCache::new().kept("codex").is_some());
}
