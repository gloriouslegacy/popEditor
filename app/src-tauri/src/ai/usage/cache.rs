// ai usage cache: 연결별 마지막 사용량을 메모리에 두고 조회 간격·동시 1건·취소를 맡는다(spec F13).
// 시각은 벽시계 하나로 잰다: 절전한 시간도 지난 시간에 들어가야 옛 값이 남지 않는다.
use super::{claude, openrouter, Failure, Reading, UsageWindow};
use chrono::{DateTime, Utc};
use popeditor_core::limits;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

type Fetched = Result<Reading, Failure>;
type Source = (
    &'static str,
    Box<dyn Fn(Arc<AtomicBool>) -> Fetched + Send + Sync>,
);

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
}

pub(crate) struct UsageCache {
    sources: Vec<Source>,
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
}

impl UsageCache {
    pub(crate) fn new() -> Self {
        let sources: Vec<Source> = vec![
            ("claude", Box::new(|c| claude::fetch(c).map(Reading::from))),
            (
                "openrouter",
                Box::new(|c| openrouter::fetch(c).map(Reading::from)),
            ),
        ];
        Self::with(sources, Utc::now)
    }

    fn with(sources: Vec<Source>, now: impl Fn() -> DateTime<Utc> + Send + Sync + 'static) -> Self {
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
    pub(crate) fn get(&self, id: &str, force: bool) -> Option<Usage> {
        let i = self.index(id)?;
        let mut state = self.lock();
        let discards = state.conns[i].discards;
        loop {
            let now = (self.now)();
            let conn = &state.conns[i];
            if conn.discards != discards {
                return Some(Usage {
                    windows: Vec::new(),
                    plan: None,
                    fetched_at: None,
                    failure: Some(Failure::Cancelled),
                });
            } else if conn.running.is_some() {
                state = self
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            } else if state.closed || conn.resting(now, force) {
                return Some(conn.usage(now));
            } else {
                self.fetch(state, i);
                state = self.lock();
            }
        }
    }

    /// 조회하거나 기다리지 않고 보관 값만 돌려준다. 조회 방법이 없는 연결이면 None.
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

    fn fetch(&self, mut state: MutexGuard<'_, State>, i: usize) {
        let cancel = Arc::new(AtomicBool::new(false));
        state.conns[i].running = Some(Arc::clone(&cancel));
        state.active += 1;
        drop(state);
        let mut landing = Landing {
            cache: self,
            i,
            cancel: Arc::clone(&cancel),
            started: Instant::now(),
            fetched: Err(Failure::Exec(io::ErrorKind::Other)),
        };
        landing.fetched = (self.sources[i].1)(cancel);
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.sources.iter().position(|(known, _)| *known == id)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Conn {
    fn resting(&self, now: DateTime<Utc>, force: bool) -> bool {
        let rest = if force {
            limits::get().usage_force_gap_secs
        } else {
            self.rest
        };
        self.last_done.is_some_and(|at| age(at, now) < rest)
    }

    fn usage(&self, now: DateTime<Utc>) -> Usage {
        let limits = limits::get();
        let keep = match self.failure {
            Some(Failure::RateLimited(_) | Failure::Unauthorized) => {
                limits.usage_stale_refused_max_secs
            }
            _ => limits.usage_stale_max_secs,
        };
        let value = self.value.as_ref().filter(|(at, _)| age(*at, now) <= keep);
        Usage {
            windows: value
                .into_iter()
                .flat_map(|(_, reading)| &reading.windows)
                .filter(|w| w.resets_at.is_none_or(|at| at > now))
                .cloned()
                .collect(),
            plan: value.and_then(|(_, reading)| reading.plan.clone()),
            fetched_at: value.map(|(at, _)| *at),
            failure: self.failure,
        }
    }

    fn land(&mut self, fetched: &Fetched, now: DateTime<Utc>) {
        let limits = limits::get();
        self.running = None;
        self.last_done = Some(now);
        self.failure = fetched.as_ref().err().copied();
        let resumed = std::mem::take(&mut self.resumed);
        if let Some(Failure::KeyMissing | Failure::KeyLocked) = self.failure {
            self.value = None;
        }
        self.rest = match fetched {
            Ok(reading) => {
                self.value = Some((now, reading.clone()));
                self.backoff = 0;
                limits.usage_auto_fresh_secs
            }
            // 0초면 기다리던 요청이 저마다 다시 조회하므로 최소 간격은 둔다.
            Err(Failure::RateLimited(secs)) => {
                secs.unwrap_or(limits.usage_rate_limit_default_secs).clamp(
                    limits.usage_force_gap_secs,
                    limits.usage_rate_limit_max_secs,
                )
            }
            Err(Failure::Unauthorized) if resumed => 0,
            Err(Failure::Unauthorized) => u64::MAX,
            Err(_) => {
                self.backoff = (self.backoff * 2)
                    .clamp(limits.usage_retry_min_secs, limits.usage_retry_max_secs);
                self.backoff
            }
        };
    }
}

/// 두 시각 사이의 초. 시계가 크게 뒤로 가도 오래된 것으로 보이게 절댓값으로 잰다.
fn age(at: DateTime<Utc>, now: DateTime<Utc>) -> u64 {
    (now - at).num_seconds().unsigned_abs()
}

/// 조회가 끝나거나 패닉해도 도는 중 표시를 풀고 기다리는 쪽을 깨운다. 취소된 조회의 결과는 버린다.
struct Landing<'a> {
    cache: &'a UsageCache,
    i: usize,
    cancel: Arc<AtomicBool>,
    started: Instant,
    /// 조회가 패닉하면 처음 값(실행 실패)이 남는다.
    fetched: Fetched,
}

impl Drop for Landing<'_> {
    fn drop(&mut self) {
        let now = (self.cache.now)();
        let mut state = self.cache.lock();
        state.active -= 1;
        let cancelled = self.cancel.load(Ordering::Relaxed);
        if !cancelled {
            state.conns[self.i].land(&self.fetched, now);
        }
        drop(state);
        self.cache.changed.notify_all();

        let conn = self.cache.sources[self.i].0;
        let ms = self.started.elapsed().as_millis();
        match &self.fetched {
            _ if cancelled => {
                log::debug!(target: "ai", "usage fetch finished conn={conn} result=cancelled elapsed_ms={ms}");
            }
            Ok(_) => {
                log::info!(target: "ai", "usage fetch finished conn={conn} result=ok elapsed_ms={ms}");
            }
            Err(f) => {
                log::warn!(target: "ai", "usage fetch finished conn={conn} result={f:?} elapsed_ms={ms}");
            }
        }
    }
}

#[cfg(test)]
impl UsageCache {
    /// Claude 조회가 폴더 `dir` 의 가짜 CLI 만 실행하는 캐시(settings 명령 테스트용).
    pub(crate) fn fake(
        dir: std::path::PathBuf,
        now: impl Fn() -> DateTime<Utc> + Send + Sync + 'static,
    ) -> Self {
        let fetch = move |cancel| {
            let locate =
                |cmd: &str| crate::ai::discover::find(cmd, None, std::slice::from_ref(&dir));
            claude::fetch_with(locate, Duration::from_secs(10), cancel).map(Reading::from)
        };
        Self::with(vec![("claude", Box::new(fetch))], now)
    }

    /// 연결 `id` 하나만 있고 조회마다 `fetch` 의 결과를 내는 캐시(settings 명령 테스트용).
    pub(crate) fn fake_source(
        id: &'static str,
        fetch: impl Fn() -> Fetched + Send + Sync + 'static,
        now: impl Fn() -> DateTime<Utc> + Send + Sync + 'static,
    ) -> Self {
        Self::with(vec![(id, Box::new(move |_| fetch()))], now)
    }
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
