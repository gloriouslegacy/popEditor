// projects: 프로젝트 저장·열기(명세 F10, s4 §6). store 저장소 · commands·manage 명령 경계.
mod commands;
mod create;
mod manage;
mod store;
mod store_fs;

pub(crate) use commands::*; // projects_create·save_design·rename·reapply(+ tauri 명령 매크로)
pub(crate) use manage::*; // projects_list·open·delete(+ tauri 명령 매크로)
pub(crate) use store::ProjectStore;
