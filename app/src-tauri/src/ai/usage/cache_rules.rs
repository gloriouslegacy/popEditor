use super::{Conn, Fetched, Usage};
use crate::ai::usage::Failure;
use chrono::{DateTime, Utc};
use popeditor_core::limits;

impl Conn {
    pub(super) fn resting(&self, now: DateTime<Utc>, force: bool) -> bool {
        let rest = if force {
            limits::get().usage_force_gap_secs
        } else {
            self.rest
        };
        self.last_done.is_some_and(|at| age(at, now) < rest)
    }

    pub(super) fn usage(&self, now: DateTime<Utc>) -> Usage {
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
            hidden: self.hidden,
        }
    }

    /// 조회한 계정(`account`)이 앞과 다르면(어느 한쪽만 모르는 때 포함) 앞 값을 버린다:
    /// 다른 계정 값을 옛 값으로 보이지 않게. 조회가 실패하거나 미뤄져도 버린다.
    pub(super) fn switch_account(&mut self, account: Option<u64>) {
        if account != self.account {
            self.value = None;
            self.account = account;
        }
    }

    pub(super) fn land(
        &mut self,
        fetched: &Fetched,
        hidden: bool,
        account: Option<u64>,
        now: DateTime<Utc>,
    ) {
        let limits = limits::get();
        self.running = None;
        self.last_done = Some(now);
        self.failure = fetched.as_ref().err().copied();
        self.hidden = hidden;
        let resumed = std::mem::take(&mut self.resumed);
        self.switch_account(account);
        if matches!(
            self.failure,
            Some(Failure::KeyMissing | Failure::KeyLocked | Failure::ModelRan)
        ) {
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
