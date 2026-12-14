// ai usage openrouter: 저장된 OpenRouter 키로 오늘 무료 요청 수를 조회한다(spec F13).
use super::{failure, Failure, UsageWindow, WindowKind};
use crate::ai::http::usage::{self, Target, UsageFail};
use crate::ai::keys::{self, KeyState};
use crate::error::AppError;
use chrono::{DateTime, NaiveTime, Utc};
use serde_json::Value;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const ID: &str = "openrouter";

#[derive(Debug, Clone, PartialEq)]
pub(super) struct FreeUsage {
    /// `FreeToday` 창.
    pub window: UsageWindow,
    /// 오늘 쓴 무료 요청 수. 한도를 넘어도 자르지 않는다.
    pub used: u64,
    pub limit: u64,
}

pub(super) fn fetch(cancel: Arc<AtomicBool>) -> Result<FreeUsage, Failure> {
    let get = |auth: &[_]| usage::get(Target::OpenRouter, auth, &cancel);
    fetch_with(keys::load, keys::status, get, Utc::now())
}

/// `get` 은 인증 헤더로 요청을 한 번 보낸다. `now` 는 요청 전 시각: 자정을 넘긴 응답이 어제 값이어도 하루 더 남지 않는다.
fn fetch_with(
    load: fn(&str) -> Result<Option<String>, AppError>,
    status: fn(&str) -> Result<KeyState, AppError>,
    get: impl FnOnce(&[(&'static str, String)]) -> Result<Vec<u8>, UsageFail>,
    now: DateTime<Utc>,
) -> Result<FreeUsage, Failure> {
    let key = match load(ID) {
        Ok(Some(key)) => key,
        Ok(None) => return Err(Failure::KeyMissing),
        Err(_) if status(ID) == Ok(KeyState::Locked) => return Err(Failure::KeyLocked),
        Err(_) => return Err(Failure::KeyStore),
    };
    let body = get(&[("Authorization", format!("Bearer {key}"))]).map_err(failure)?;
    parse(&body, now).ok_or(Failure::Unreadable)
}

/// 쓴 수·한도가 0 이상 정수가 아니거나 한도가 0 이면 None. 하루는 UTC 기준이다.
fn parse(body: &[u8], now: DateTime<Utc>) -> Option<FreeUsage> {
    let reply: Value = serde_json::from_slice(body).ok()?;
    let today = &reply["data"]["free_model_daily_requests"];
    let used = today["used"].as_u64()?;
    let limit = today["limit"].as_u64().filter(|n| *n > 0)?;
    let tomorrow = now.date_naive().succ_opt();
    Some(FreeUsage {
        window: UsageWindow {
            kind: WindowKind::FreeToday,
            used_percent: (used as f64 / limit as f64 * 100.0).min(100.0),
            resets_at: tomorrow.map(|day| day.and_time(NaiveTime::MIN).and_utc()),
        },
        used,
        limit,
    })
}

#[cfg(test)]
#[path = "openrouter_tests.rs"]
mod tests;
