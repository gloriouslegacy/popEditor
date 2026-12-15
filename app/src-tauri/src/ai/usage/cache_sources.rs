#[cfg(test)]
use super::UsageCache;
use super::{Ask, Fetch, Fetched, Lookup, Outcome};
use crate::ai::usage::codex::{self, CodexUsage};
use crate::ai::usage::{agy, claude, codex_server, openrouter, Failure, Reading};
#[cfg(test)]
use chrono::{DateTime, Utc};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
#[cfg(test)]
use std::time::Duration;

type CodexFetched = Result<CodexUsage, Failure>;

pub(super) fn all() -> Vec<Lookup> {
    vec![
        ("claude", cli(|c| claude::fetch(c).map(Reading::from))),
        (
            "codex",
            Box::new(|ask| codex_with(ask, codex::fetch, codex_server::fetch)),
        ),
        ("agy", cli(|c| agy::fetch(c).map(Reading::from))),
        (
            "openrouter",
            anytime(|c| openrouter::fetch(c).map(Reading::from)),
        ),
    ]
}

/// CLI 를 띄우지 않는 조회. CLI 가 허용되지 않아도 돈다.
pub(super) fn anytime(fetch: impl Fn(Arc<AtomicBool>) -> Fetched + Send + Sync + 'static) -> Fetch {
    Box::new(move |ask| fetch(Arc::clone(&ask.cancel)).into())
}

/// CLI 를 띄우는 조회. CLI 가 허용되지 않으면 띄우지 않고 미룬다.
pub(super) fn cli(fetch: impl Fn(Arc<AtomicBool>) -> Fetched + Send + Sync + 'static) -> Fetch {
    Box::new(move |ask| match ask.cli {
        true => fetch(Arc::clone(&ask.cancel)).into(),
        false => Outcome::Deferred(None),
    })
}

/// 토큰 조회(`token`, 계정 지문과 결과)가 app-server 로 읽으라고 하면 `server` 로 읽는다.
/// app-server 는 CLI 라 허용되지 않으면 띄우지 않고 미룬다. API 키 로그인은 숨김.
pub(super) fn codex_with(
    ask: &Ask,
    token: impl FnOnce(Arc<AtomicBool>) -> (Option<u64>, CodexFetched),
    server: impl FnOnce(Arc<AtomicBool>) -> CodexFetched,
) -> Outcome {
    let (account, got) = token(Arc::clone(&ask.cancel));
    let got = match got {
        Ok(CodexUsage::NeedsAppServer) if !ask.cli => return Outcome::Deferred(account),
        Ok(CodexUsage::NeedsAppServer) => server(Arc::clone(&ask.cancel)),
        got => got,
    };
    let (fetched, hidden) = match got {
        Ok(CodexUsage::Read { windows, plan }) => (Ok(Reading { windows, plan }), false),
        Ok(CodexUsage::NotSubscription) => (Ok(Vec::new().into()), true),
        // app-server 는 창이 없으면 실패를 낸다.
        Ok(CodexUsage::NeedsAppServer) => (Err(Failure::Unreadable), false),
        Err(f) => (Err(f), false),
    };
    Outcome::Done {
        fetched,
        hidden,
        account,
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
