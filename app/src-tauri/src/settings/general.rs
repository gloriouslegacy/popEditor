// settings::general: 일반·정보 항목(spec F12 D6·F14) — 테마·AI 창 글자 크기·맞춤법 검사·자동 업데이트 확인·화면 언어.
// 읽기는 칸마다 관용: 빠진 칸은 기본값, 모르는 값은 그 칸만 기본값 + WARN(design/connect.md V-3).
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Theme {
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ChatFont {
    Small,
    Medium,
    Large,
}

/// 화면 언어(spec F14). `system` = OS 언어를 따름(판정은 화면).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Language {
    System,
    Ko,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct General {
    pub(crate) theme: Theme,
    pub(crate) chat_font: ChatFont,
    pub(crate) spellcheck: bool,
    pub(crate) auto_update: bool,
    pub(crate) language: Language,
}

impl Default for General {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            chat_font: ChatFont::Medium,
            spellcheck: true,
            auto_update: true,
            language: Language::System,
        }
    }
}

/// 파일의 `general` 값(없거나 객체가 아니면 모두 기본값).
pub(super) fn from_value(general: &Value) -> General {
    let d = General::default();
    General {
        theme: field(general, "theme", d.theme),
        chat_font: field(general, "chatFont", d.chat_font),
        spellcheck: field(general, "spellcheck", d.spellcheck),
        auto_update: field(general, "autoUpdate", d.auto_update),
        language: field(general, "language", d.language),
    }
}

fn field<T: DeserializeOwned>(general: &Value, name: &str, default: T) -> T {
    let Some(v) = general.get(name) else {
        return default;
    };
    serde_json::from_value(v.clone()).unwrap_or_else(|_| {
        log::warn!(target: "settings", "settings general unknown value, using default field={name}");
        default
    })
}
