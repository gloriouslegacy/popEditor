// skills::select: 요청에 넣을 스킬 고르기(F15 출력, s56-structure §3-3). 판정은 순수 함수 `select`, jobs 는 `for_request`.
// 화면(settings/skillPick/pick.ts)이 같은 판정을 가지므로 shared/fixtures/skills/select.json 을 두 쪽 시험이 함께 읽는다.

use popeditor_core::limits;

use super::builtin;
use super::frontmatter::{When, Where};
use super::store::{Skill, SkillStore};
use crate::error::{text_in, AppError, ErrorCode, Lang};
use crate::settings::SettingsStore;

/// 요청을 보내는 곳(F15 쓰는 곳).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Generate,
    Edit,
}

/// 지시문 스킬 구역에 넣을 스킬 하나(jobs/skill_block). 기본 스킬 제목은 한국어 문구 — 지시문은 한국어 한 벌(F14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picked {
    pub(crate) title: String,
    pub(crate) body: String,
}

pub(crate) fn for_request(
    store: &SkillStore,
    settings: &SettingsStore,
    place: Place,
    chips: &[String],
) -> Result<Vec<Picked>, AppError> {
    let list = store.list(settings)?;
    let skills = select(&list, place, chips)?;
    log::debug!(target: "skills", "skills picked place={place:?} chips={} count={}", chips.len(), skills.len());
    Ok(skills.into_iter().map(picked).collect())
}

/// `list` 는 store.list 순서(기본 4종 → 내 스킬 이름순)라야 한다. 켜진 스스로 쓰기 중 쓰는 곳이 맞는 것(목록 순)
/// → 칩만으로 고른 것(고른 순), 같은 스킬은 한 번(이름 대소문자 무시). 칩이 없는 이름·꺼짐·쓰는 곳 불일치면
/// E_FORMAT field `L_FIELD_SKILLS`(F15 가정, 몰래 빼지 않음). 본문 바이트 합이 상한을 넘으면 E_SKILL_TOTAL{limit KiB}.
pub(crate) fn select<'a>(
    list: &'a [Skill],
    place: Place,
    chips: &[String],
) -> Result<Vec<&'a Skill>, AppError> {
    let usable = |s: &&Skill| s.meta.enabled && fits(s.meta.place, place);
    let mut out: Vec<&Skill> = list
        .iter()
        .filter(|s| s.meta.when == When::Auto && usable(s))
        .collect();
    for chip in chips {
        let skill = list
            .iter()
            .find(|s| s.meta.name.eq_ignore_ascii_case(chip))
            .filter(usable)
            .ok_or_else(|| {
                let params = [
                    ("field", "L_FIELD_SKILLS"),
                    ("example", "L_SKILL_CHIP_EXAMPLE"),
                ];
                AppError::new(ErrorCode::Format, &params)
            })?;
        if !out.iter().any(|o| o.meta.name == skill.meta.name) {
            out.push(skill);
        }
    }
    let max = limits::get().skills_request_max_bytes;
    if out.iter().map(|s| s.body.len()).sum::<usize>() > max {
        let limit = (max >> 10).to_string();
        return Err(AppError::new(ErrorCode::SkillTotal, &[("limit", &limit)]));
    }
    Ok(out)
}

fn fits(place: Where, to: Place) -> bool {
    matches!(
        (place, to),
        (Where::Both, _) | (Where::Generate, Place::Generate) | (Where::Edit, Place::Edit)
    )
}

fn picked(skill: &Skill) -> Picked {
    let title = match builtin::get(&skill.meta.name).filter(|_| skill.builtin) {
        Some(b) => text_in(Lang::Ko, b.title_key).to_owned(),
        None => skill.meta.title.clone(),
    };
    Picked {
        title,
        body: skill.body.clone(),
    }
}

#[cfg(test)]
#[path = "select_tests.rs"]
mod tests;
