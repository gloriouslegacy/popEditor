// projects 목록·열기·삭제 명령(명세 F10, s4 §6). 경계(spawn_blocking·종단 로그 한 줄)는 commands::blocking, 파일 일은 store.
use chrono::{DateTime, FixedOffset};
use log::Level;
use popeditor_core::{refit, ProjectMeta};
use tauri::AppHandle;

use super::commands::{blocking, check_design, found, id6};
use super::store::{ListItem, Opened, ProjectStore};
use crate::error::AppError;

/// 프로젝트 목록(`{id, meta}`): 수정 시각 최신 순. 손상은 `meta: null`(열 수 없음, 삭제만)로 맨 뒤 id 순.
#[tauri::command]
pub(crate) async fn projects_list(app: AppHandle) -> Result<Vec<ListItem>, AppError> {
    blocking(app, "list", Level::Debug, String::new(), list, |items| {
        let broken = items.iter().filter(|i| i.meta.is_none()).count();
        format!("count={} broken={broken}", items.len())
    })
    .await
}

/// 프로젝트 열기(메타·시안). 없는 id·형식 밖 id = null, 손상 = E_FILE_BROKEN.
#[tauri::command]
pub(crate) async fn projects_open(app: AppHandle, id: String) -> Result<Option<Opened>, AppError> {
    let ctx = format!("id={:?}", id6(&id));
    blocking(app, "open", Level::Info, ctx, move |s| open(s, &id), found).await
}

/// 프로젝트 삭제(화면 확인창 뒤). 그 폴더만 지운다(내보낸 파일 무관). 없는 id·형식 밖 id 도 성공(이미 없음).
#[tauri::command]
pub(crate) async fn projects_delete(app: AppHandle, id: String) -> Result<(), AppError> {
    let ctx = format!("id={:?}", id6(&id));
    let run = move |s: &ProjectStore| s.delete(&id);
    let ok = |d: &bool| format!("deleted={d}");
    blocking(app, "delete", Level::Info, ctx, run, ok)
        .await
        .map(drop)
}

/// store 는 id 순으로 주고 정렬은 안정 정렬이라 같은 시각·손상끼리는 id 순이 남는다.
fn list(store: &ProjectStore) -> Result<Vec<ListItem>, AppError> {
    let mut items = store.list()?;
    items.sort_by_cached_key(|i| std::cmp::Reverse(updated(i)));
    Ok(items)
}

/// 정렬 키(오프셋이 달라도 실제 시각으로 비교): 손상 None < 시각을 못 읽음 Some(None) < 시각.
fn updated(item: &ListItem) -> Option<Option<DateTime<FixedOffset>>> {
    let meta = item.meta.as_ref()?;
    Some(DateTime::parse_from_rfc3339(&meta.updated_at).ok())
}

/// canvas ≠ 프리셋 복사본(재적용이 두 파일 사이에서 끊김)이면 WARN 후 복사본 크기로 refit → 검사 → design.json
/// 다시 쓰기(s4 §6, updatedAt 은 그대로). 쓰기·검사 실패는 열기 실패(E_SAVE·E_FORMAT).
fn open(store: &ProjectStore, id: &str) -> Result<Option<Opened>, AppError> {
    let Some(Opened { meta, design }) = store.open(id)? else {
        return Ok(None);
    };
    let (c, p) = (&design.canvas, &meta.preset);
    if (c.w, c.h) == (p.w, p.h) {
        return Ok(Some(Opened { meta, design }));
    }
    log::warn!(target: "projects", "canvas differs from preset copy, refit and rewrite id={id} canvas={}x{} preset={}x{}", c.w, c.h, p.w, p.h);
    let design = refit(design, p.w, p.h);
    let check = |m: &mut ProjectMeta| check_design(&design, &m.preset);
    let saved = store.save_design(id, &design, &meta.updated_at, check)?;
    Ok(saved.map(|meta| Opened { meta, design }))
}

#[cfg(test)]
#[path = "manage_tests.rs"]
mod tests;
