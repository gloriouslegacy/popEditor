// settings 일반 항목 명령 `settings_set_general`(spec F12 D6)과 창 테마 값(design/connect.md V-10).
// commands.rs 의 하위 모듈(`#[path]`), 종단 로그는 `run_unit`.
use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::login_commands::run_unit;
use crate::error::AppError;
use crate::settings::general::{General, Theme};
use crate::settings::{format_error, SettingsStore};

/// 저장한 테마 → 창 테마(boot 창 생성·`settings_set_general`). `system` 은 None = OS 설정을 따름.
pub(crate) fn window_theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Dark => Some(tauri::Theme::Dark),
        Theme::Light => Some(tauri::Theme::Light),
    }
}

fn parse<T: DeserializeOwned>(v: &Value) -> Option<T> {
    T::deserialize(v).ok()
}

/// 명령 인자 검사. 빠진 값·다른 자료형·목록 밖은 E_FORMAT(field = 인자 이름).
pub(super) fn from_args(
    theme: &Value,
    chat_font: &Value,
    spellcheck: &Value,
    auto_update: &Value,
    language: &Value,
) -> Result<General, AppError> {
    Ok(General {
        theme: parse(theme).ok_or_else(|| format_error("theme", "system"))?,
        chat_font: parse(chat_font).ok_or_else(|| format_error("chatFont", "medium"))?,
        spellcheck: parse(spellcheck).ok_or_else(|| format_error("spellcheck", "true"))?,
        auto_update: parse(auto_update).ok_or_else(|| format_error("autoUpdate", "true"))?,
        language: parse(language).ok_or_else(|| format_error("language", "system"))?,
    })
}

/// 다섯 값을 한 번에 저장하고 저장한 값을 돌려준 뒤 메인 창 테마를 맞춘다. 쓰기 실패 E_SAVE(메모리는 이전 값).
/// 인자를 `Value` 로 받는 이유: 자료형이 틀린 직접 호출도 Tauri 해석 오류가 아니라 E_FORMAT 이 되게.
#[tauri::command]
pub(crate) async fn settings_set_general(
    app: AppHandle,
    theme: Option<Value>,
    chat_font: Option<Value>,
    spellcheck: Option<Value>,
    auto_update: Option<Value>,
    language: Option<Value>,
) -> Result<General, AppError> {
    let [theme, font, spell, auto, lang] =
        [theme, chat_font, spellcheck, auto_update, language].map(Option::unwrap_or_default);
    let general = from_args(&theme, &font, &spell, &auto, &lang);
    let next = general.clone();
    run_unit("set_general", String::new(), move || {
        let next = next?;
        let theme = next.theme;
        app.state::<SettingsStore>().update(|p| p.general = next)?;
        apply_theme(&app, theme);
        Ok(())
    })
    .await?;
    general
}

/// 저장은 끝났으므로 창 테마 실패는 WARN 만(다음 시작 때 boot 가 저장 값으로 창을 만든다).
fn apply_theme(app: &AppHandle, theme: Theme) {
    let Some(window) = app.get_webview_window("main") else {
        log::warn!(target: "settings", "set_general window theme skipped, main window missing");
        return;
    };
    if let Err(e) = window.set_theme(window_theme(theme)) {
        log::warn!(target: "settings", "set_general window theme failed theme={theme:?} err={e}");
    }
}

#[cfg(test)]
#[path = "general_tests.rs"]
mod tests;
