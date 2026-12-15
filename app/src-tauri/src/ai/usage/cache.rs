// ai usage cache: 연결별 마지막 사용량을 메모리에 두고 조회 간격·동시 1건·취소를 맡는다(spec F13).
// 시각은 벽시계 하나로 잰다: 절전한 시간도 지난 시간에 들어가야 옛 값이 남지 않는다.
use super::{Failure, Reading, UsageWindow};
use chrono::{DateTime, Utc};
use popeditor_core::limits;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

type Fetched = Result<Reading, Failure>;
/// CLI 허용 여부와 상관없이 도는 조회.
#[cfg(test)]
type Source = (
    &'static str,
    Box<dyn Fn(Arc<AtomicBool>) -> Fetched + Send + Sync>,
);
type Fetch = Box<dyn Fn(&Ask) -> Outcome + Send + Sync>;
type Lookup = (&'static str, Fetch);

/// 조회 한 번의 맥락. `cli` 가 거짓이면 CLI 를 띄우지 않는다(생성·로그인 중).
struct Ask {
    cancel: Arc<AtomicBool>,
    cli: bool,
}

/// 조회 한 번의 결과.
enum Outcome {
    /// CLI 를 띄워야 하는데 허용되지 않아 조회하지 않았다. 그 전에 읽은 계정 지문(아는 연결만)이
    /// 앞과 같으면 보관 값을 그대로 둔다.
    Deferred(Option<u64>),
    /// `hidden` 은 보일 사용량이 없는 로그인, `account` 는 조회한 계정의 지문(아는 연결만).
    Done {
        fetched: Fetched,
        hidden: bool,
        account: Option<u64>,
    },
}

impl From<Fetched> for Outcome {
    fn from(fetched: Fetched) -> Self {
        Self::Done {
            fetched,
            hidden: false,
            account: None,
        }
    }
}

/// 화면으로 줄 한 연결의 사용량.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Usage {
    /// 초기화 시각이 지난 창은 빠져 있다.
    pub windows: Vec<UsageWindow>,
    /// 마지막 성공 때의 계정 종류. `fetched_at` 과 함께 사라진다.
    pub plan: Option<String>,
    /// 마지막 성공 시각. 옛 값을 쓰는 시간이 지났으면 None.
    pub fetched_at: Option<DateTime<Utc>>,
    /// 마지막 조회가 실패했으면 그 종류.
    pub failure: Option<Failure>,
    /// 보일 사용량이 없는 로그인(API 키로 로그인한 Codex). 창·오류가 없다.
    pub hidden: bool,
}

pub(crate) struct UsageCache {
    sources: Vec<Lookup>,
    now: Box<dyn Fn() -> DateTime<Utc> + Send + Sync>,
    state: Mutex<State>,
    /// 조회가 끝나거나 취소될 때마다 알린다.
    changed: Condvar,
}

struct State {
    /// `sources` 와 같은 순서.
    conns: Vec<Conn>,
    /// 아직 안 끝난 조회 수(취소돼 정리 중인 것 포함).
    active: usize,
    closed: bool,
}

#[derive(Default)]
struct Conn {
    value: Option<(DateTime<Utc>, Reading)>,
    failure: Option<Failure>,
    last_done: Option<DateTime<Utc>>,
    /// `last_done` 부터 자동 조회를 쉬는 초.
    rest: u64,
    /// 이어진 실패의 마지막 대기 초. 성공하면 0.
    backoff: u64,
    /// 도는 조회의 취소 표시. 취소된 조회는 여기서 빠진다.
    running: Option<Arc<AtomicBool>>,
    /// 조회가 도는 동안 `resume` 이 불렸다.
    resumed: bool,
    /// `discard` 가 불린 수. 기다리는 동안 바뀌었으면 새로 조회하지 않고 끝낸다.
    discards: u64,
    hidden: bool,
    /// 마지막으로 조회한 계정의 지문.
    account: Option<u64>,
}

impl UsageCache {
    pub(crate) fn new() -> Self {
        Self::lookups(sources::all(), Utc::now)
    }

    #[cfg(test)]
    fn with(sources: Vec<Source>, now: impl Fn() -> DateTime<Utc> + Send + Sync + 'static) -> Self {
        let sources = sources.into_iter().map(|(id, f)| (id, sources::anytime(f)));
        Self::lookups(sources.collect(), now)
    }

    fn lookups(
        sources: Vec<Lookup>,
        now: impl Fn() -> DateTime<Utc> + Send + Sync + 'static,
    ) -> Self {
        let conns = sources.iter().map(|_| Conn::default()).collect();
        Self {
            sources,
            now: Box::new(now),
            state: Mutex::new(State {
                conns,
                active: 0,
                closed: false,
            }),
            changed: Condvar::new(),
        }
    }

    /// 조회할 때가 됐으면 조회하고 아니면 보관 값을 돌려준다. `force` 는 직접 새로고침(최소 간격만 지킴).
    /// 도는 조회가 있으면 그 결과를 기다린다. 조회 방법이 없는 연결이면 None.
    #[cfg(test)]
    pub(crate) fn get(&self, id: &str, force: bool) -> Option<Usage> {
        self.get_with(id, force, true).map(|(usage, _)| usage)
    }

    /// `get` 과 같되 `cli` 가 거짓이면(생성·로그인 중) CLI 를 띄워야 하는 조회는 하지 않고
    /// 보관 값과 함께 미뤘다고(참) 알린다. CLI 를 띄우지 않는 조회는 그대로 한다.
    /// 도는 조회는 CLI 일 수 있어 `cli` 가 거짓이면 기다리지 않고 미룬다.
    pub(crate) fn get_with(&self, id: &str, force: bool, cli: bool) -> Option<(Usage, bool)> {
        let i = self.index(id)?;
        let mut state = self.lock();
        let discards = state.conns[i].discards;
        loop {
            let now = (self.now)();
            let conn = &state.conns[i];
            if conn.discards != discards {
                let dropped = Usage {
                    failure: Some(Failure::Cancelled),
                    ..Conn::default().usage(now)
                };
                return Some((dropped, false));
            } else if conn.running.is_some() && !cli {
                return Some((conn.usage(now), true));
            } else if conn.running.is_some() {
                state = self
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            } else if state.closed || conn.resting(now, force) {
                return Some((conn.usage(now), false));
            } else {
                let deferred = self.fetch(state, i, cli);
                state = self.lock();
                // 조회 도중 값을 버렸으면 미뤘어도 맨 위에서 취소로 끝낸다.
                if deferred && state.conns[i].discards == discards {
                    return Some((state.conns[i].usage((self.now)()), true));
                }
            }
        }
    }

    /// 조회하거나 기다리지 않고 보관 값만 돌려준다. 조회 방법이 없는 연결이면 None.
    #[cfg(test)]
    pub(crate) fn kept(&self, id: &str) -> Option<Usage> {
        let i = self.index(id)?;
        let state = self.lock();
        Some(state.conns[i].usage((self.now)()))
    }

    /// 값을 버리고 도는 조회를 취소한다(로그인·계정 바꾸기·키 교체). 취소된 조회를 기다리던 요청은 새로 조회한다.
    pub(crate) fn invalidate(&self, id: &str) {
        self.reset(id, 0);
    }

    /// 값을 버리고 도는 조회를 취소한다(사용량 조회 끔·로그아웃·이 앱에서 쓰지 않기·키 삭제).
    /// 그때 기다리던 요청은 새로 조회하지 않고 값 없이 `Cancelled` 로 끝난다.
    pub(crate) fn discard(&self, id: &str) {
        self.reset(id, 1);
    }

    fn reset(&self, id: &str, discards: u64) {
        if let Some(i) = self.index(id) {
            let conn = &mut self.lock().conns[i];
            let fresh = Conn {
                discards: conn.discards + discards,
                ..Conn::default()
            };
            if let Some(cancel) = std::mem::replace(conn, fresh).running {
                cancel.store(true, Ordering::Relaxed);
            }
            self.changed.notify_all();
        }
    }

    /// 토큰 거절로 쉬던 자동 조회를 다시 허용한다(그 연결로 생성이 성공한 뒤).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "401 뒤 조회 재개(F13 T13.3)가 부름")
    )]
    pub(crate) fn resume(&self, id: &str) {
        if let Some(i) = self.index(id) {
            let conn = &mut self.lock().conns[i];
            conn.resumed = conn.running.is_some();
            if conn.failure == Some(Failure::Unauthorized) {
                conn.rest = 0;
            }
        }
    }

    /// 앱 종료용. 도는 조회를 모두 취소하고 정리되기를 기다린다. 그 뒤로는 조회하지 않는다.
    pub(crate) fn cancel_all(&self) {
        let mut state = self.lock();
        state.closed = true;
        for cancel in state.conns.iter_mut().filter_map(|c| c.running.take()) {
            cancel.store(true, Ordering::Relaxed);
        }
        self.changed.notify_all();
        let limit = Duration::from_secs(limits::get().usage_exit_wait_secs);
        let (state, _) = self
            .changed
            .wait_timeout_while(state, limit, |s| s.active > 0)
            .unwrap_or_else(PoisonError::into_inner);
        if state.active > 0 {
            log::warn!(target: "ai", "usage fetch still running at exit count={}", state.active);
        }
    }

    /// 미뤘으면 참.
    fn fetch(&self, mut state: MutexGuard<'_, State>, i: usize, cli: bool) -> bool {
        let cancel = Arc::new(AtomicBool::new(false));
        state.conns[i].running = Some(Arc::clone(&cancel));
        state.active += 1;
        drop(state);
        let mut landing = Landing {
            cache: self,
            i,
            cancel: Arc::clone(&cancel),
            started: Instant::now(),
            outcome: Err(Failure::Exec(io::ErrorKind::Other)).into(),
        };
        landing.outcome = (self.sources[i].1)(&Ask { cancel, cli });
        matches!(landing.outcome, Outcome::Deferred(_))
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.sources.iter().position(|(known, _)| *known == id)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 조회가 끝나거나 패닉해도 도는 중 표시를 풀고 기다리는 쪽을 깨운다. 취소되거나 미룬 조회는 결과를 두지 않는다.
struct Landing<'a> {
    cache: &'a UsageCache,
    i: usize,
    cancel: Arc<AtomicBool>,
    started: Instant,
    /// 조회가 패닉하면 처음 값(실행 실패)이 남는다.
    outcome: Outcome,
}

impl Drop for Landing<'_> {
    fn drop(&mut self) {
        let now = (self.cache.now)();
        let mut state = self.cache.lock();
        state.active -= 1;
        let cancelled = self.cancel.load(Ordering::Relaxed);
        let conn = &mut state.conns[self.i];
        match &self.outcome {
            _ if cancelled => {}
            Outcome::Deferred(account) => {
                conn.running = None;
                conn.switch_account(*account);
            }
            Outcome::Done {
                fetched,
                hidden,
                account,
            } => conn.land(fetched, *hidden, *account, now),
        }
        drop(state);
        self.cache.changed.notify_all();

        let conn = self.cache.sources[self.i].0;
        let ms = self.started.elapsed().as_millis();
        match &self.outcome {
            _ if cancelled => {
                log::debug!(target: "ai", "usage fetch finished conn={conn} result=cancelled elapsed_ms={ms}");
            }
            Outcome::Deferred(_) => {
                log::debug!(target: "ai", "usage fetch deferred conn={conn} reason=cli_busy");
            }
            Outcome::Done { fetched: Ok(_), .. } => {
                log::info!(target: "ai", "usage fetch finished conn={conn} result=ok elapsed_ms={ms}");
            }
            Outcome::Done {
                fetched: Err(f), ..
            } => {
                log::warn!(target: "ai", "usage fetch finished conn={conn} result={f:?} elapsed_ms={ms}");
            }
        }
    }
}

#[path = "cache_rules.rs"]
mod rules;

#[path = "cache_sources.rs"]
mod sources;

#[cfg(test)]
#[path = "cache_fakes.rs"]
mod fakes;

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
