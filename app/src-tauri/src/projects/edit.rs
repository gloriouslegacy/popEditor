// projects 수정 명령: 대화 기록·AI 수정 기록·되돌리기(명세 F7, design-format F7-4). 쓰기는 모두 `lock()` 안에서
// `existing_meta` 확인 → history.rs(가드 인자)·원자적 쓰기 순서로. 저장 경계라 명령 직접 호출도 F7-1 검증을 받는다.
use log::Level;
use popeditor_core::{
    limits, normalize_chat_entry, validate_chat_entry, ChatEntry, ChatProvider, ChatResult, Design,
    InvalidKind, ProjectMeta,
};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::commands::{blocking, check_design, format_error, found, id6, now};
use super::history::{Appended, History};
use super::store::{ProjectStore, MAX_META_BYTES};
use super::store_fs::{design_max, to_json, write_json};
use crate::error::{AppError, ErrorCode};

/// store.rs 와 같은 파일 이름(그쪽 상수는 비공개).
const DESIGN_FILE: &str = "design.json";
const META_FILE: &str = "project.json";
/// provider name 상한(char) — create.rs `FIELD_MAX_CHARS` 와 같은 값(F7-1 "기존 짧은 필드 상한").
const PROVIDER_MAX_CHARS: usize = 255;
/// provider id(lastProvider 로 저장) 상한 — 형식은 ai 제공자 id(`claude`·`codex`·`agy`)처럼 소문자·숫자·`-`.
const PROVIDER_ID_MAX_CHARS: usize = 32;

/// 화면이 보내는 기록 한 건(`{result, user, provider, before?, after?, summary?, code?, message?}`).
#[derive(Deserialize)]
pub(crate) struct EditRecord {
    user: String,
    provider: ChatProvider,
    #[serde(flatten)]
    result: Recorded,
}

#[derive(Deserialize)]
#[serde(tag = "result", rename_all = "camelCase")]
enum Recorded {
    Ok {
        before: Design,
        after: Design,
        summary: String,
    },
    Failed {
        code: String,
        message: String,
    },
    NotApplied,
}

/// 기록 뒤 메타와 chat 쓰기 결과(None = 새 v 로 건너뜀 또는 실패 WARN).
struct Saved {
    meta: ProjectMeta,
    appended: Option<Appended>,
}

/// `projects_history` 응답. history.rs 의 `History`(projects 안에서만 보임)와 같은 모양.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HistoryReply {
    chat: Vec<ChatEntry>,
    can_undo: bool,
}

/// 열 때: 대화 기록과 되돌리기 가능 여부. 없는 id = null.
#[tauri::command]
pub(crate) async fn projects_history(
    app: AppHandle,
    id: String,
) -> Result<Option<HistoryReply>, AppError> {
    let ctx = format!("id={:?}", id6(&id));
    let run = move |s: &ProjectStore| {
        let h = s.history(&id)?;
        Ok(h.map(|History { chat, can_undo }| HistoryReply { chat, can_undo }))
    };
    blocking(app, "history", Level::Debug, ctx, run, found).await
}

/// AI 수정 결과 기록(성공·실패·취소·적용 안 함). 성공(변경 ≥1)만 undo·design 을 쓴다. 없는 id = null.
#[tauri::command]
pub(crate) async fn projects_record_edit(
    app: AppHandle,
    id: String,
    record: EditRecord,
) -> Result<Option<ProjectMeta>, AppError> {
    let kind = match &record.result {
        Recorded::Ok { .. } => "ok",
        Recorded::Failed { .. } => "failed",
        Recorded::NotApplied => "notApplied",
    };
    let ctx = format!(
        "id={:?} kind={kind} user_chars={}",
        id6(&id),
        record.user.chars().count()
    );
    let run = move |s: &ProjectStore| record_edit(s, &id, record, &now());
    let saved = blocking(
        app,
        "record_edit",
        Level::Info,
        ctx,
        run,
        |s: &Option<Saved>| match s.as_ref().map(|s| s.appended.as_ref()) {
            None => "found=false".to_owned(),
            Some(Some(a)) => format!("entries={} dropped={}", a.entries, a.dropped),
            Some(None) => "chat=skipped".to_owned(),
        },
    );
    Ok(saved.await?.map(|s| s.meta))
}

/// 마지막 AI 수정 직전 시안으로 되돌린다(1단계). 없는 id = null, 되돌릴 것 없음·무효 = E_FORMAT(field undo).
#[tauri::command]
pub(crate) async fn projects_undo(app: AppHandle, id: String) -> Result<Option<Design>, AppError> {
    let ctx = format!("id={:?}", id6(&id));
    let run = move |s: &ProjectStore| undo(s, &id, &now());
    blocking(app, "undo", Level::Info, ctx, run, found).await
}

/// 검사(문장·코드·제공자 → before/after) 뒤 F7-4 순서: 변경 ≥1 이면 ① undo(before) ② design(after),
/// 늘 ③ chat, 성공이면 ④ project(`lastProvider`, 변경 ≥1 때만 `updatedAt`). ①② 실패 = E_SAVE, ③④ 실패 = WARN 후 성공.
/// ①② 가 읽기 상한을 넘으면 E_FILE_SIZE, ① 전에 ② 크기도 확인해 아무것도 쓰지 않는다.
fn record_edit(
    store: &ProjectStore,
    id: &str,
    record: EditRecord,
    now: &str,
) -> Result<Option<Saved>, AppError> {
    let (entry, designs) = into_entry(record, now)?;
    let provider = entry.provider.id.clone();
    let guard = store.lock();
    let Some(mut meta) = store.existing_meta(id)? else {
        return Ok(None);
    };
    let changed = match designs {
        Some((before, after)) => {
            check_design(&before, &meta.preset)?;
            check_design(&after, &meta.preset)?;
            let changed = serde_json::to_value(&before).ok() != serde_json::to_value(&after).ok();
            if changed {
                to_json(id, DESIGN_FILE, &after, design_max())?;
                store.write_undo(&guard, id, now, before)?;
                write_json(&store.path(id), id, DESIGN_FILE, &after, design_max())?;
            }
            Some(changed)
        }
        None => None,
    };
    let appended = store.append_chat(&guard, id, entry).unwrap_or_else(|e| {
        log::warn!(target: "projects", "edit chat not saved project={} {}", id6(id), e.for_log());
        None
    });
    if let Some(changed) = changed {
        let prev = (
            meta.last_provider.replace(provider),
            meta.updated_at.clone(),
        );
        if changed {
            meta.updated_at = now.to_owned();
        }
        if let Err(e) = write_json(&store.path(id), id, META_FILE, &meta, MAX_META_BYTES) {
            log::warn!(target: "projects", "edit meta not saved, last provider kept project={} {}", id6(id), e.for_log());
            (meta.last_provider, meta.updated_at) = prev;
        }
    }
    Ok(Some(Saved { meta, appended }))
}

/// 기록 항목(`at = now`, 검사 뒤 정리)과 성공 결과의 (before, after).
fn into_entry(
    record: EditRecord,
    now: &str,
) -> Result<(ChatEntry, Option<(Design, Design)>), AppError> {
    let (result, designs) = match record.result {
        Recorded::Ok {
            before,
            after,
            summary,
        } => (ChatResult::Ok { summary }, Some((before, after))),
        Recorded::Failed { code, message } => (ChatResult::Failed { code, message }, None),
        Recorded::NotApplied => (ChatResult::NotApplied, None),
    };
    let mut entry = ChatEntry {
        at: now.to_owned(),
        user: record.user,
        provider: record.provider,
        result,
    };
    check_entry(&entry)?;
    normalize_chat_entry(&mut entry);
    Ok((entry, designs))
}

/// 제공자 id 소문자·숫자·`-` 1~32자, name 1~255자(E_FORMAT provider) → 문장 trim 1~`editMessageMaxChars`(E_RANGE user)
/// → 실패 코드 형식(E_FORMAT code).
fn check_entry(e: &ChatEntry) -> Result<(), AppError> {
    let p = &e.provider;
    let id_ok = (1..=PROVIDER_ID_MAX_CHARS).contains(&p.id.len())
        && p.id
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'));
    let name_ok = !p.name.trim().is_empty() && p.name.chars().count() <= PROVIDER_MAX_CHARS;
    if !id_ok || !name_ok {
        return Err(format_error("provider", "claude")
            .with_cause("provider id not in format or name empty or too long"));
    }
    match validate_chat_entry(e).first() {
        None => Ok(()),
        Some(i) if i.kind == InvalidKind::Range => {
            let max = limits::get().edit_message_max_chars.to_string();
            let params = [("field", i.field), ("min", "1"), ("max", &*max)];
            Err(AppError::new(ErrorCode::Range, &params))
        }
        Some(i) => Err(format_error(i.field, "E_TIMEOUT").with_cause(format_args!("{i:?}"))),
    }
}

/// undo.json 읽기·검증 → design.json → undo.json 지움 → project.json `updatedAt`. design 쓰기 실패 = E_SAVE(아무것도 안 바뀜),
/// 지움·메타 쓰기 실패 = WARN 후 성공(다시 되돌려도 같은 시안).
fn undo(store: &ProjectStore, id: &str, now: &str) -> Result<Option<Design>, AppError> {
    let guard = store.lock();
    let Some(mut meta) = store.existing_meta(id)? else {
        return Ok(None);
    };
    let Some(undo) = store.read_undo(id, &meta.preset) else {
        return Err(format_error("undo", "undo.json").with_cause("no valid undo"));
    };
    write_json(&store.path(id), id, DESIGN_FILE, &undo.design, design_max())?;
    if let Err(e) = store.remove_undo(&guard, id) {
        log::warn!(target: "projects", "undo not removed, same design on retry project={} {}", id6(id), e.for_log());
    }
    meta.updated_at = now.to_owned();
    if let Err(e) = write_json(&store.path(id), id, META_FILE, &meta, MAX_META_BYTES) {
        log::warn!(target: "projects", "undo meta not saved, updatedAt kept project={} {}", id6(id), e.for_log());
    }
    Ok(Some(undo.design))
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
