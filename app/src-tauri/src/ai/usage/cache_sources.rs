use super::Source;
#[cfg(test)]
use super::{Fetched, UsageCache};
use crate::ai::usage::{claude, openrouter, Reading};
#[cfg(test)]
use chrono::{DateTime, Utc};
#[cfg(test)]
use std::time::Duration;

pub(super) fn all() -> Vec<Source> {
    vec![
        ("claude", Box::new(|c| claude::fetch(c).map(Reading::from))),
        (
            "openrouter",
            Box::new(|c| openrouter::fetch(c).map(Reading::from)),
        ),
    ]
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
