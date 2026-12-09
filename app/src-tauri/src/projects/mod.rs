// projects: 프로젝트 저장·열기(명세 F10, s4 §6). store 저장소 · commands 명령 경계.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "목록·삭제 명령이 붙기 전의 저장소 함수(ProjectStore::list·delete)"
    )
)]

mod commands;
mod store;

pub(crate) use commands::*; // projects_create·save_design·rename·reapply(+ tauri 명령 매크로)
pub(crate) use store::ProjectStore;
