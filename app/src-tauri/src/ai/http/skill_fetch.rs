// ai http skill_fetch: 공개 깃허브 스킬 폴더의 SKILL.md 를 contents API 로 GET 한 번(spec F15, connect.md V-1).
// `api.github.com` 은 생성 호출의 허용 호스트가 아니다 — 이 파일이 만든 주소 하나로만 `once` 에 보낸다.
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use popeditor_core::limits;
use reqwest::Method;
use serde_json::Value;

use super::client::Timing;
use super::once::{once, OnceRequest};
use crate::error::{AppError, ErrorCode};

const BASE: &str = "https://api.github.com";
const USER_AGENT: &str = concat!("popEditor/", env!("CARGO_PKG_VERSION"));
const SKILL_FILE: &str = "SKILL.md";
const MIB: f64 = 1_048_576.0;

/// SKILL.md 원문 바이트. 조각은 skills 링크 검사를 거친 값이지만 URL 경로에 넣기 전에 여기서 다시 본다.
pub(crate) fn fetch(
    owner: &str,
    repo: &str,
    branch: &str,
    folder: &str,
) -> Result<Vec<u8>, AppError> {
    let deadline = Duration::from_secs(limits::get().skill_download_deadline_secs);
    fetch_at(BASE, [owner, repo, branch, folder], deadline)
}

fn fetch_at(base: &str, parts: [&str; 4], deadline: Duration) -> Result<Vec<u8>, AppError> {
    let url = url_of(base, parts)?;
    let headers = [
        ("Accept", "application/vnd.github+json".to_owned()),
        ("User-Agent", USER_AGENT.to_owned()),
    ];
    // F15 링크 가져오기에는 취소 단추가 없어 마감까지 기다린다.
    let never = AtomicBool::new(false);
    let req = OnceRequest {
        log_id: "skill_fetch",
        method: Method::GET,
        url: &url,
        headers: &headers,
        body: None,
        limit: limits::get().skill_download_max_bytes,
        deadline,
        cancel: &never,
        timing: Timing::PROD,
    };
    let reply = once(&req, &url)
        .map_err(|fail| download().with_cause(format!("skill fetch fail={fail:?}")))?;
    match reply.status {
        200 => decode(&reply.body),
        300..=399 | 404 => Err(not_found(format!("status={}", reply.status))),
        status => Err(download().with_cause(format!("skill fetch status={status}"))),
    }
}

/// `{base}/repos/{owner}/{repo}/contents/{folder}/SKILL.md?ref={branch}`. 조각이 어긋나면 E_SKILL_LINK(요청 0회).
fn url_of(base: &str, [owner, repo, branch, folder]: [&str; 4]) -> Result<String, AppError> {
    let ok =
        [owner, repo, branch].iter().all(|p| is_segment(p)) && folder.split('/').all(is_segment);
    if !ok {
        return Err(AppError::new(ErrorCode::SkillLink, &[]).with_cause("skill fetch bad segment"));
    }
    Ok(format!(
        "{base}/repos/{owner}/{repo}/contents/{folder}/{SKILL_FILE}?ref={branch}"
    ))
}

/// skills/link.rs 의 조각 규칙과 같다: `[A-Za-z0-9._-]` 1자 이상, `.`·`..` 아님.
fn is_segment(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// 파일 객체(`type: file`·`encoding: base64`)만 받는다. 폴더 목록(배열)·다른 type 은 찾을 수 없음.
fn decode(body: &[u8]) -> Result<Vec<u8>, AppError> {
    let root: Value =
        serde_json::from_slice(body).map_err(|_| not_found("response is not json".to_owned()))?;
    let field = |k: &str| root.get(k).and_then(Value::as_str);
    let content = match (field("type"), field("encoding"), field("content")) {
        (Some("file"), Some("base64"), Some(content)) => content,
        _ => return Err(not_found("response is not a base64 file".to_owned())),
    };
    let packed: String = content
        .chars()
        .filter(|c| !matches!(c, '\n' | '\r'))
        .collect();
    let bytes = STANDARD
        .decode(packed)
        .map_err(|_| download().with_cause("skill fetch bad base64"))?;
    let l = limits::get();
    let cap = l.skill_body_max_bytes + l.skill_frontmatter_max_bytes;
    if bytes.len() > cap {
        // skills::size_error 와 같은 규칙(1MiB 미만은 정수 KiB) — ai 는 skills 를 import 하지 않아 복제.
        let (code, limit) = if cap < 1 << 20 {
            (ErrorCode::FileSizeKib, (cap >> 10).to_string())
        } else {
            (ErrorCode::FileSize, (cap as f64 / MIB).to_string())
        };
        let params = [("file", SKILL_FILE), ("limit", limit.as_str())];
        return Err(AppError::new(code, &params)
            .with_cause(format!("skill fetch decoded bytes={}", bytes.len())));
    }
    Ok(bytes)
}

fn download() -> AppError {
    AppError::new(ErrorCode::SkillDownload, &[])
}

fn not_found(cause: String) -> AppError {
    AppError::new(ErrorCode::SkillNotFound, &[]).with_cause(format!("skill fetch {cause}"))
}

#[cfg(test)]
#[path = "skill_fetch_tests.rs"]
mod tests;
