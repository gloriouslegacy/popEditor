// skills: 스킬(F15) 저장·가져오기·내보내기·요청에 넣을 스킬 고르기(s56-structure §1).
mod builtin;
mod commands;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장·가져오기(F15)가 부른다")
)]
mod frontmatter;
mod import;
mod import_commands;
mod import_link;
mod link;
mod rules;
mod select;
mod store;
mod zip_io;

pub(crate) use commands::*; // skills_list·get·save·delete·set_enabled(+ tauri 명령 매크로)
pub(crate) use import_commands::*; // skills_import_folder·zip·text·export(+ tauri 명령 매크로)
pub(crate) use import_link::*; // skills_import_link(+ tauri 명령 매크로)
pub(crate) use select::{for_request, Picked, Place};
pub(crate) use store::SkillStore;

/// 기본 스킬 수(jobs 칩 개수 사전 상한).
pub(crate) const BUILTIN_COUNT: usize = builtin::BUILTIN_NAMES.len();
