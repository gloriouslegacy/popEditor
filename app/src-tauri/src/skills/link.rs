// skills::link: 공개 깃허브 스킬 폴더 링크 형식 검사(F15, s56-structure §1-4). 네트워크 없음 — 받기는 ai skill_source.
// 브랜치 이름에 `/` 가 있으면 첫 조각만 브랜치로 본다(메인 결정 2026-12-15, s56-structure §10 Q5).

use popeditor_core::limits;

use crate::error::{AppError, ErrorCode};

const PREFIX: &str = "https://github.com/";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct GithubPath {
    pub(crate) owner: String,
    pub(crate) repo: String,
    pub(crate) branch: String,
    /// 조각 1개 이상을 `/` 로 이은 저장소 안 폴더 경로.
    pub(crate) folder: String,
}

/// `https://github.com/<owner>/<repo>/tree/<branch>/<folder…>` 꼴만 받는다(끝 `/` 하나 허용).
/// 조각은 `[A-Za-z0-9._-]` 1자 이상이고 `.`·`..` 가 아니어야 한다 — `%`·`?`·`#`·`@`·`:` 는 이 규칙으로 막힌다.
/// 거부는 모두 E_SKILL_LINK, params 없음(사용자 값을 싣지 않음, F14 T14.5).
pub(crate) fn parse(link: &str) -> Result<GithubPath, AppError> {
    let link = link.trim();
    if link.len() > limits::get().link_url_max_bytes {
        return Err(bad());
    }
    let rest = match (link.get(..PREFIX.len()), link.get(PREFIX.len()..)) {
        (Some(head), Some(rest)) if head.eq_ignore_ascii_case(PREFIX) => rest,
        _ => return Err(bad()),
    };
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let parts: Vec<&str> = rest.split('/').collect();
    if !parts.iter().all(|p| is_segment(p)) {
        return Err(bad());
    }
    match parts.as_slice() {
        [owner, repo, "tree", branch, folder @ ..] if !folder.is_empty() => Ok(GithubPath {
            owner: (*owner).to_owned(),
            repo: (*repo).to_owned(),
            branch: (*branch).to_owned(),
            folder: folder.join("/"),
        }),
        _ => Err(bad()),
    }
}

fn is_segment(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn bad() -> AppError {
    AppError::new(ErrorCode::SkillLink, &[])
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
