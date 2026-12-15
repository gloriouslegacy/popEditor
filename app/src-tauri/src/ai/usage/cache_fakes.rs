// 사용량 캐시의 테스트용 생성자(cache.rs 의 `#[cfg(test)]` 하위 모듈, settings 명령 테스트가 씀).
use super::{sources, Ask, Lookup, Outcome, UsageCache};
use crate::ai::usage::codex::CodexUsage;
use crate::ai::usage::{UsageWindow, WindowKind};
use chrono::{DateTime, Utc};

impl UsageCache {
    /// 모든 조회를 CLI 를 띄우는 조회로 바꾼다: `cli` 가 거짓이면 미룬다.
    pub(crate) fn cli_only(self) -> Self {
        let wrap = |(id, fetch): Lookup| -> Lookup {
            (
                id,
                Box::new(move |ask| match ask.cli {
                    true => fetch(ask),
                    false => Outcome::Deferred(None),
                }),
            )
        };
        Self {
            sources: self.sources.into_iter().map(wrap).collect(),
            ..self
        }
    }

    /// Codex 만 있고 토큰 조회가 `api_key` 면 API 키 로그인, 아니면 주간 40% 를 읽는 캐시.
    pub(crate) fn fake_codex(
        api_key: bool,
        now: impl Fn() -> DateTime<Utc> + Send + Sync + 'static,
    ) -> Self {
        let fetch = move |ask: &Ask| {
            let token = |_| {
                let windows = vec![UsageWindow {
                    kind: WindowKind::Weekly,
                    used_percent: 40.0,
                    resets_at: None,
                }];
                let got = match api_key {
                    true => CodexUsage::NotSubscription,
                    false => CodexUsage::Read {
                        windows,
                        plan: None,
                    },
                };
                (None, Ok(got))
            };
            sources::codex_with(ask, token, |_| panic!("unexpected app-server run"))
        };
        Self::lookups(vec![("codex", Box::new(fetch))], now)
    }
}
