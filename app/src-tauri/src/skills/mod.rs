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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 링크 가져오기 명령(F15)이 부른다")
)]
mod link;
mod rules;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "jobs 생성·수정 요청 배선(F15)이 부른다")
)]
mod select;
mod store;
mod zip_io;

pub(crate) use commands::*; // skills_list·get·save·delete·set_enabled(+ tauri 명령 매크로)
pub(crate) use import_commands::*; // skills_import_folder·zip·text·export(+ tauri 명령 매크로)
pub(crate) use select::Picked;
pub(crate) use store::SkillStore;
