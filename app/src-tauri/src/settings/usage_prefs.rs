// settings 사용량 표시 설정(spec F13): 파일 `ai` 아래 네 칸의 값 타입·관용 읽기와 명령 `settings_set_usage`.
// commands.rs 의 하위 모듈(`#[path]`), 종단 로그는 `run_unit`.
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::conn_commands::subs;
use super::login_commands::run_unit;
use crate::ai::usage::UsageCache;
use crate::error::AppError;
use crate::settings::{format_error, SettingsStore};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum UsageDisplay {
    Used,
    Remaining,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum UsageFormat {
    Compact,
    Verbose,
}

/// 사용량을 조회하는 연결(연결 id 와 같은 이름).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum UsageConn {
    Claude,
    Codex,
    Agy,
    Openrouter,
}

/// 파일 칸·`settings_get` 의 `usage`·명령 응답이 같은 모양.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UsagePrefs {
    /// `구독 사용량 조회`. 끄면 CLI 조회도 토큰 파일 읽기도 하지 않는다.
    pub(crate) sub_usage: bool,
    pub(crate) usage_display: UsageDisplay,
    pub(crate) usage_format: UsageFormat,
    /// 상태줄·팝업에서 숨긴 연결(중복 없음).
    pub(crate) usage_hidden: Vec<UsageConn>,
}

impl Default for UsagePrefs {
    fn default() -> Self {
        Self {
            sub_usage: true,
            usage_display: UsageDisplay::Used,
            usage_format: UsageFormat::Compact,
            usage_hidden: Vec::new(),
        }
    }
}

/// 저장된 값을 잃었을 때의 값: 사용자가 껐던 조회를 되살리지 않도록 `subUsage` 는 끔.
pub(in crate::settings) fn lost() -> UsagePrefs {
    UsagePrefs {
        sub_usage: false,
        ..UsagePrefs::default()
    }
}

/// 파일의 `ai` 값. 빠진 칸은 기본값, 이상한 값은 그 칸만 기본값(`subUsage` 는 끔) + WARN.
pub(in crate::settings) fn from_value(ai: &Value) -> UsagePrefs {
    if !ai.is_null() && !ai.is_object() {
        log::warn!(target: "settings", "settings ai not an object, usage lookup off");
        return lost();
    }
    let d = UsagePrefs::default();
    UsagePrefs {
        sub_usage: field(ai, "subUsage", d.sub_usage, false, parse),
        usage_display: field(ai, "usageDisplay", d.usage_display, d.usage_display, parse),
        usage_format: field(ai, "usageFormat", d.usage_format, d.usage_format, parse),
        usage_hidden: field(ai, "usageHidden", Vec::new(), Vec::new(), hidden),
    }
}

fn field<T>(
    ai: &Value,
    name: &str,
    missing: T,
    invalid: T,
    read: impl FnOnce(&Value) -> Option<T>,
) -> T {
    let Some(v) = ai.get(name) else {
        return missing;
    };
    read(v).unwrap_or_else(|| {
        log::warn!(target: "settings", "settings usage unknown value, using fallback field={name}");
        invalid
    })
}

fn parse<T: DeserializeOwned>(v: &Value) -> Option<T> {
    T::deserialize(v).ok()
}

/// 목록 밖 id·중복이 있으면 None.
fn hidden(v: &Value) -> Option<Vec<UsageConn>> {
    let ids: Vec<UsageConn> = parse(v)?;
    let dup = (1..ids.len()).any(|i| ids[..i].contains(&ids[i]));
    (!dup).then_some(ids)
}

/// 명령 인자 검사. 빠진 값·다른 자료형·목록 밖·중복은 E_FORMAT(field = 인자 이름).
pub(super) fn from_args(
    sub_usage: &Value,
    usage_display: &Value,
    usage_format: &Value,
    usage_hidden: &Value,
) -> Result<UsagePrefs, AppError> {
    Ok(UsagePrefs {
        sub_usage: parse(sub_usage).ok_or_else(|| format_error("subUsage", "true"))?,
        usage_display: parse(usage_display).ok_or_else(|| format_error("usageDisplay", "used"))?,
        usage_format: parse(usage_format).ok_or_else(|| format_error("usageFormat", "compact"))?,
        usage_hidden: hidden(usage_hidden)
            .ok_or_else(|| format_error("usageHidden", r#"["claude","codex"]"#))?,
    })
}

/// 네 값을 한 번에 저장하고 저장한 값을 돌려준다. 쓰기 실패 E_SAVE(메모리는 이전 값).
/// 인자를 `Value` 로 받는 이유: 자료형이 틀린 직접 호출도 Tauri 해석 오류가 아니라 E_FORMAT 이 되게.
#[tauri::command]
pub(crate) async fn settings_set_usage(
    app: AppHandle,
    sub_usage: Option<Value>,
    usage_display: Option<Value>,
    usage_format: Option<Value>,
    usage_hidden: Option<Value>,
) -> Result<UsagePrefs, AppError> {
    let [sub, display, format, hidden] =
        [sub_usage, usage_display, usage_format, usage_hidden].map(Option::unwrap_or_default);
    let usage = from_args(&sub, &display, &format, &hidden);
    let next = usage.clone();
    run_unit("set_usage", String::new(), move || {
        let (store, cache) = (app.state::<SettingsStore>(), app.state::<UsageCache>());
        set_usage(&store, &cache, next?)
    })
    .await?;
    usage
}

/// 저장한 뒤 조회가 꺼져 있으면 구독 연결의 사용량 값을 버린다.
pub(super) fn set_usage(
    store: &SettingsStore,
    cache: &UsageCache,
    usage: UsagePrefs,
) -> Result<(), AppError> {
    let off = !usage.sub_usage;
    store.update(|p| p.usage = usage)?;
    if off {
        subs().for_each(|id| cache.discard(id));
    }
    Ok(())
}

#[cfg(test)]
#[path = "usage_prefs_tests.rs"]
mod tests;
