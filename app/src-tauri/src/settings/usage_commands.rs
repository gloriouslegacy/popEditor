// settings 사용량 조회 명령 `settings_usage`(spec F13, design/connect.md 공개 명령 표). commands.rs 의 하위 모듈(`#[path]`).
// 조회 실패 기록은 캐시가 남긴다. 응답·로그에 CLI 출력·계정·경로를 넣지 않는다.
use std::collections::BTreeMap;
use std::time::Instant;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::login_session::Logins;
use super::usage_prefs::UsageConn;
use super::{join_error, short};
use crate::ai::conn::{Conn, Group, Transport, CONNS};
use crate::ai::usage::{Failure, Usage, UsageCache, UsageWindow, WindowKind};
use crate::ai::{board, run, Inputs, StatusCache, StatusRow, SubState};
use crate::error::AppError;
use crate::settings::{format_error, Prefs, SettingsStore};

/// 한 연결의 사용량. 쓸 수 있는 옛 값이 있으면 `windows` 와 `error` 가 함께 온다.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UsageRow {
    provider: &'static str,
    windows: Vec<WindowRow>,
    /// 계정 종류(모르면 null).
    plan: Option<String>,
    fetched_at: Option<String>,
    /// `failed` | `denied` | `limited` | `outdated` | `keyLocked`.
    error: Option<&'static str>,
    /// CLI 조회를 미뤄 보관 값만 실었다(화면이 다시 묻는다).
    deferred: bool,
    /// 보일 사용량이 없는 로그인(API 키로 로그인한 Codex). 화면이 그 연결을 뺀다.
    hidden: bool,
}

/// kind `fiveHour` | `weekly` | `modelWeekly` | `freeToday`. used·limit 은 `freeToday` 의 요청 수.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowRow {
    kind: &'static str,
    model: Option<String>,
    used_percent: f64,
    resets_at: Option<String>,
    used: Option<u64>,
    limit: Option<u64>,
}

/// 4개 밖 provider·참거짓이 아닌 force 는 E_FORMAT. 인자를 `Value` 로 받는 이유는 `settings_set_usage` 와 같다.
#[tauri::command]
pub(crate) async fn settings_usage(
    app: AppHandle,
    provider: Option<Value>,
    force: Option<Value>,
) -> Result<UsageRow, AppError> {
    let started = Instant::now();
    let [provider, force] = [provider, force].map(Option::unwrap_or_default);
    let result = match from_args(&provider, &force) {
        Ok((conn, force)) => tauri::async_runtime::spawn_blocking(move || {
            let store = app.state::<SettingsStore>();
            let rows = app.state::<StatusCache>().snapshot();
            let busy = app.state::<Logins>().busy() || run::cli_busy();
            let cache = app.state::<UsageCache>();
            read(&cache, || store.get(), rows.as_deref(), busy, conn, force)
        })
        .await
        .map_err(|e| join_error("usage", &e)),
        Err(e) => Err(e),
    };
    let id = short(provider.as_str().unwrap_or("-"));
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(row) => {
            let (error, deferred) = (row.error.unwrap_or("-"), row.deferred);
            log::debug!(target: "settings", "usage result=ok provider={id:?} error={error} deferred={deferred} ms={ms}");
        }
        Err(e) => {
            log::log!(target: "settings", e.level(), "usage result=rejected provider={id:?} {} ms={ms}", e.for_log());
        }
    }
    result
}

fn from_args(provider: &Value, force: &Value) -> Result<(&'static Conn, bool), AppError> {
    let conn = CONNS
        .iter()
        .find(|c| *provider == c.id && UsageConn::deserialize(provider).is_ok())
        .ok_or_else(|| format_error("provider", "claude"))?;
    let force = (force.as_bool()).ok_or_else(|| format_error("force", "true"))?;
    Ok((conn, force))
}

/// `busy` 는 시안 생성·수정이나 로그인·로그아웃이 도는 중: 그동안 CLI 를 띄워야 하는 조회는 하지 않고 보관 값만 준다.
fn read(
    cache: &UsageCache,
    prefs: impl Fn() -> Prefs,
    rows: Option<&[StatusRow]>,
    busy: bool,
    conn: &Conn,
    force: bool,
) -> UsageRow {
    if !allowed(&prefs(), rows, conn) {
        return empty(conn.id, None);
    }
    let cli = !busy || conn.transport != Transport::Cli;
    let got = cache.get_with(conn.id, force, cli);
    // 위에서 설정을 읽은 직후 꺼져 값 버리기가 조회보다 먼저 끝났으면 새 값이 남는다.
    if !allowed(&prefs(), rows, conn) {
        cache.discard(conn.id);
        return empty(conn.id, None);
    }
    to_row(conn.id, got)
}

/// 구독은 `구독 사용량 조회` 가 켜져 있고 `연결됨` 일 때만 읽는다. 로그인 중이면 그 앞 상태로 본다.
fn allowed(prefs: &Prefs, rows: Option<&[StatusRow]>, conn: &Conn) -> bool {
    if conn.group != Group::Sub {
        return true;
    }
    let states = board(&Inputs {
        rows,
        keys: &BTreeMap::new(),
        non_sub: &[],
        logging_in: None,
        disabled: &prefs.disabled,
        order: crate::ai::conn::sub_order(),
    });
    prefs.usage.sub_usage && states.subs.contains(&(conn.id, SubState::Connected))
}

fn empty(provider: &'static str, error: Option<&'static str>) -> UsageRow {
    UsageRow {
        provider,
        windows: Vec::new(),
        plan: None,
        fetched_at: None,
        error,
        deferred: false,
        hidden: false,
    }
}

/// `got` 은 캐시의 값과 미룸 여부. 조회 방법이 없는 연결(None)은 `failed`.
fn to_row(provider: &'static str, got: Option<(Usage, bool)>) -> UsageRow {
    let Some((mut usage, deferred)) = got else {
        return empty(provider, Some("failed"));
    };
    usage.windows.sort_by(|a, b| a.kind.cmp(&b.kind));
    UsageRow {
        provider,
        windows: usage.windows.into_iter().map(window_row).collect(),
        plan: usage.plan,
        fetched_at: usage.fetched_at.map(rfc3339),
        error: usage.failure.and_then(error_str),
        deferred,
        hidden: usage.hidden,
    }
}

fn window_row(window: UsageWindow) -> WindowRow {
    let (kind, model, counts) = match window.kind {
        WindowKind::FiveHour => ("fiveHour", None, None),
        WindowKind::Weekly => ("weekly", None, None),
        WindowKind::ModelWeekly(name) => ("modelWeekly", Some(name), None),
        WindowKind::FreeToday { used, limit } => ("freeToday", None, Some((used, limit))),
    };
    let (used, limit) = counts.unzip();
    WindowRow {
        kind,
        model,
        used_percent: window.used_percent,
        resets_at: window.resets_at.map(rfc3339),
        used,
        limit,
    }
}

fn error_str(failure: Failure) -> Option<&'static str> {
    match failure {
        Failure::Unauthorized => Some("denied"),
        Failure::RateLimited(_) => Some("limited"),
        Failure::KeyLocked => Some("keyLocked"),
        Failure::Outdated => Some("outdated"),
        Failure::Cancelled | Failure::KeyMissing => None,
        _ => Some("failed"),
    }
}

fn rfc3339(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[cfg(test)]
#[path = "usage_commands_tests.rs"]
mod tests;
