// skills::import_link: 깃허브 스킬 폴더 링크 가져오기 명령 skills_import_link(F15, s56-structure §1-2·§1-4).
// 받은 바이트는 붙여넣기와 같은 흐름(`import::import_text`)을 탄다. 링크·스킬 이름은 로그·오류 params 에 싣지 않는다(F14).

use log::Level;
use popeditor_core::limits;
use tauri::{AppHandle, Manager};

use super::import_commands::ImportResult;
use super::store::SkillStore;
use super::{blocking, import, link};
use crate::ai::skill_source;
use crate::error::{AppError, ErrorCode};

/// 형식 밖 링크는 네트워크 전에 E_SKILL_LINK. 대화상자가 없어 취소(null)도 없다.
/// 받기는 블로킹 스레드에서 스킬 저장 락 밖에서 한다(최대 30초).
#[tauri::command]
pub(crate) async fn skills_import_link(
    app: AppHandle,
    link: String,
    overwrite: bool,
) -> Result<ImportResult, AppError> {
    let f = move |a: &AppHandle| import_link(&a.state(), &link, overwrite, skill_source::fetch);
    blocking(app, "import_link", Level::Info, |_| false, f).await
}

/// `fetch(owner, repo, branch, folder)` 는 시험에서 가짜로 바꾼다. 받기 실패 코드는 그대로 올린다.
fn import_link(
    store: &SkillStore,
    link: &str,
    overwrite: bool,
    fetch: impl FnOnce(&str, &str, &str, &str) -> Result<Vec<u8>, AppError>,
) -> Result<ImportResult, AppError> {
    // `parse` 는 trim 뒤 길이를 본다 — 공백으로 부풀린 원문은 trim 전에 같은 상한으로 막는다.
    if link.len() > limits::get().link_url_max_bytes {
        return Err(AppError::new(ErrorCode::SkillLink, &[])
            .with_cause(format_args!("link bytes={}", link.len())));
    }
    let path = link::parse(link)?;
    let bytes = fetch(&path.owner, &path.repo, &path.branch, &path.folder)?;
    import::import_text(store, &bytes, overwrite).map(Into::into)
}

#[cfg(test)]
#[path = "import_link_tests.rs"]
mod tests;
