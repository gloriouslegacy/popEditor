// settings::skill_prefs: 파일 최상위 `skills.builtin{이름: bool}` — 기본 스킬 켜기(spec F15, nav-drafts/s56-structure.md §4-1).
// settings 는 기본 스킬 이름 목록을 모른다: 이름 형식만 보고 목록 검사는 부르는 skills 쪽. 칸이 없는 이름 = 켬.
use std::collections::BTreeMap;

use popeditor_core::limits;
use serde::Serialize;
use serde_json::Value;

use super::{format_error, SettingsStore};
use crate::error::AppError;

/// 외부 입력 사전 검사 상한: 읽어 들이는 항목 수.
const MAX_ENTRIES: usize = 16;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct SkillPrefs {
    builtin: BTreeMap<String, bool>,
}

impl SkillPrefs {
    #[cfg_attr(not(test), expect(dead_code, reason = "skills 저장소(F15)가 읽는다"))]
    pub(crate) fn builtin_enabled(&self, name: &str) -> bool {
        self.builtin.get(name).copied().unwrap_or(true)
    }
}

impl SettingsStore {
    /// 이름 형식 밖 = E_FORMAT(쓰지 않음). 저장 실패 = E_SAVE, 메모리는 이전 값.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "skills 켜기 명령(F15)이 부른다")
    )]
    pub(crate) fn set_skill_builtin(&self, name: &str, on: bool) -> Result<(), AppError> {
        if !valid_name(name) {
            return Err(format_error("name", "copy-polish"));
        }
        self.update(|p| {
            p.skills.builtin.insert(name.to_owned(), on);
        })
    }
}

/// `^[a-z0-9]+(-[a-z0-9]+)*$`, 1~skillNameMaxChars 자.
fn valid_name(name: &str) -> bool {
    let part_ok = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    name.len() <= limits::get().skill_name_max_chars && name.split('-').all(part_ok)
}

/// 파일의 `skills` 값. 없으면 빈 맵. 모양이 다르면 빈 맵, 이름 형식 밖·bool 아님·상한 넘는 항목은 그 항목만 버림 — 둘 다 WARN 한 줄.
pub(super) fn from_value(skills: &Value) -> SkillPrefs {
    let builtin = &skills["builtin"];
    if !(skills.is_null() || skills.is_object()) || !(builtin.is_null() || builtin.is_object()) {
        log::warn!(target: "settings", "settings skills not an object, builtin skills on");
        return SkillPrefs::default();
    }
    let (mut kept, mut dropped, mut names) = (BTreeMap::new(), 0, Vec::new());
    for (name, v) in builtin.as_object().into_iter().flatten() {
        match v.as_bool() {
            Some(on) if valid_name(name) && kept.len() < MAX_ENTRIES => {
                kept.insert(name.clone(), on);
            }
            _ => {
                dropped += 1;
                if valid_name(name) {
                    names.push(name.as_str());
                }
            }
        }
    }
    if dropped > 0 {
        log::warn!(target: "settings", "settings skills builtin entries dropped, those skills on count={dropped} names={names:?}");
    }
    SkillPrefs { builtin: kept }
}

#[cfg(test)]
#[path = "skill_prefs_tests.rs"]
mod tests;
