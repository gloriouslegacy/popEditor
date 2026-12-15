// skills: 스킬(F15) 저장·가져오기·내보내기·요청에 넣을 스킬 고르기(s56-structure §1).
mod builtin;
mod commands;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장·가져오기(F15)가 부른다")
)]
mod frontmatter;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 가져오기 명령(F15)이 부른다")
)]
mod import;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 링크 가져오기 명령(F15)이 부른다")
)]
mod link;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장·가져오기 명령(F15)이 부른다")
)]
mod rules;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "jobs 생성·수정 요청 배선(F15)이 부른다")
)]
mod select;
mod store;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills zip 가져오기·내보내기 명령(F15)이 부른다")
)]
mod zip_io;

pub(crate) use commands::*; // skills_list·get·save·delete·set_enabled(+ tauri 명령 매크로)
pub(crate) use store::SkillStore;
