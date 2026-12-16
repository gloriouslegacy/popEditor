// projects: 프로젝트 저장·열기(명세 F10, s4 §6)·대화 기록·되돌리기(F7). store·history 저장소 · commands·manage·edit 명령 경계.
mod commands;
mod create;
mod edit;
mod history;
mod manage;
#[cfg_attr(not(test), expect(dead_code, reason = "export 출력(F9)이 부른다"))]
pub(crate) mod read; // open_for_export·asset — export 읽기 전용
mod store;
mod store_fs;

pub(crate) use commands::*; // projects_create·save_design·rename·reapply(+ tauri 명령 매크로)
pub(crate) use edit::*; // projects_history·record_edit·undo(+ tauri 명령 매크로)
pub(crate) use manage::*; // projects_list·open·delete(+ tauri 명령 매크로)
pub(crate) use store::ProjectStore;
