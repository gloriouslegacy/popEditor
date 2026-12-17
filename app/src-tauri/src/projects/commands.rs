// projects 명령: 생성·자동 저장·이름 변경·최신 프리셋 재적용(명세 F10, s4 §6). 입력 사전 검사와 core 오류 → E_ 코드는
// 여기서, 파일 일은 store. 명령은 async + spawn_blocking(파일 I/O·자산 복사가 async 런타임을 막지 않게, 락은 store 안에서만).
use std::time::Instant;

use log::Level;
use popeditor_core::{
    refit, validate_design, validate_file_safe_name, validate_preset, Design, Preset, ProjectMeta,
};
use serde_json::value::RawValue;
use tauri::{AppHandle, Manager};

use super::create::{create, CreateRequest};
use super::store::{Opened, ProjectStore};
use crate::error::{AppError, ErrorCode};

/// 시안 카드 선택 → 새 프로젝트(새 id). tmp 의 첨부 전부와 presets/assets 의 시안이 쓰는 프리셋 로고를 프로젝트 폴더로 복사한다.
#[tauri::command]
pub(crate) async fn projects_create(
    app: AppHandle,
    request: CreateRequest,
    language: String,
) -> Result<ProjectMeta, AppError> {
    let ctx = format!("attachments={}", request.attachments.len());
    let run = move |s: &ProjectStore| create(s, request, &language, &now());
    blocking(app, "create", Level::Info, ctx, run, |m| {
        format!("id={:?}", id6(&m.id))
    })
    .await
}

/// 자동 저장. 시안을 그 프로젝트의 프리셋 복사본으로 검사한다. 없는 id·형식 밖 id = null.
/// 시안은 RawValue 로 받는다 — 타입 인자면 모양이 틀린 값이 E_IPC 가 되므로 경계에서 E_RANGE·E_FORMAT 으로 거부(F24 T24.5).
#[tauri::command]
pub(crate) async fn projects_save_design(
    app: AppHandle,
    id: String,
    design: Box<RawValue>,
) -> Result<Option<ProjectMeta>, AppError> {
    let ctx = format!("id={:?}", id6(&id));
    let run = move |s: &ProjectStore| save_design(s, &id, &parse_design(&design)?, &now());
    blocking(app, "save_design", Level::Debug, ctx, run, found).await
}

/// 이름 변경(trim 뒤 1~60자, 파일명 규칙). 없는 id·형식 밖 id = null.
#[tauri::command]
pub(crate) async fn projects_rename(
    app: AppHandle,
    id: String,
    name: String,
) -> Result<Option<ProjectMeta>, AppError> {
    let ctx = format!("id={:?}", id6(&id));
    let run = move |s: &ProjectStore| rename(s, &id, &name, &now());
    blocking(app, "rename", Level::Info, ctx, run, found).await
}

/// 최신 프리셋 다시 적용(확인창 뒤, 화면이 presets.get 으로 받은 값). 균일 맞춤한 시안과 새 메타. 없는 id = null.
#[tauri::command]
pub(crate) async fn projects_reapply(
    app: AppHandle,
    id: String,
    preset: Preset,
) -> Result<Option<Opened>, AppError> {
    let ctx = format!("id={:?} w={} h={}", id6(&id), preset.w, preset.h);
    let run = move |s: &ProjectStore| reapply(s, &id, preset, &now());
    blocking(app, "reapply", Level::Info, ctx, run, found).await
}

/// 블로킹 스레드에서 실행하고 종단 한 줄: 성공은 `level`, 실패는 `e.level()`·원인 포함(baseline D6-1). 패닉 = E_IPC.
pub(super) async fn blocking<T, F>(
    app: AppHandle,
    op: &'static str,
    level: Level,
    ctx: String,
    f: F,
    ok: impl FnOnce(&T) -> String,
) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce(&ProjectStore) -> Result<T, AppError> + Send + 'static,
{
    let started = Instant::now();
    let result = tauri::async_runtime::spawn_blocking(move || f(&app.state::<ProjectStore>()))
        .await
        .unwrap_or_else(|e| {
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            let cmd = format!("projects_{op}");
            Err(AppError::new(ErrorCode::Ipc, &[("cmd", &cmd)])
                .with_cause(format!("task join failed panic={panic}")))
        });
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(v) => log::log!(target: "projects", level, "{op} result=ok {ctx} {} ms={ms}", ok(v)),
        Err(e) => {
            log::log!(target: "projects", e.level(), "{op} result=rejected {ctx} {} ms={ms}", e.for_log())
        }
    }
    result
}

fn save_design(
    store: &ProjectStore,
    id: &str,
    design: &Design,
    now: &str,
) -> Result<Option<ProjectMeta>, AppError> {
    store.save_design(id, design, now, |meta| check_design(design, &meta.preset))
}

/// 바이트 상한(`designFileMaxBytes`)을 넘으면 파싱 전에 E_RANGE, 모양이 틀리면 E_FORMAT(원인에 serde 위치).
fn parse_design(raw: &RawValue) -> Result<Design, AppError> {
    let len = raw.get().len();
    let max = popeditor_core::limits::get().design_file_max_bytes;
    if len > max {
        let max = max.to_string();
        let params = [("field", "L_FIELD_DESIGN"), ("min", "1"), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params).with_cause(format!("bytes={len}")));
    }
    serde_json::from_str(raw.get())
        .map_err(|e| format_error("L_FIELD_DESIGN", "Design").with_cause(format!("input {e:?}")))
}

/// trim 뒤 빈칸 E_REQUIRED · 60자 초과 E_RANGE · 파일명 규칙 E_FILENAME. 어긋나면 쓰지 않는다.
fn rename(
    store: &ProjectStore,
    id: &str,
    name: &str,
    now: &str,
) -> Result<Option<ProjectMeta>, AppError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::new(ErrorCode::Required, &[("field", "name")]));
    }
    let max = popeditor_core::limits::get().project_name_max_chars;
    if name.chars().count() > max {
        let max = max.to_string();
        let params = [("field", "name"), ("min", "1"), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params));
    }
    if !validate_file_safe_name("name", name).is_empty() {
        return Err(AppError::new(ErrorCode::Filename, &[]));
    }
    store.rename(id, name, now)
}

/// 프리셋 검사 → 원래 프리셋(presetSourceId)인지 → 균일 맞춤 → 시안 검사 → design.json 먼저, project.json 나중 → undo.json 지움.
pub(super) fn reapply(
    store: &ProjectStore,
    id: &str,
    preset: Preset,
    now: &str,
) -> Result<Option<Opened>, AppError> {
    check_preset(&preset)?;
    let Some(opened) = store.open(id)? else {
        return Ok(None);
    };
    if preset.id != opened.meta.preset_source_id {
        return Err(
            format_error("preset", "Preset").with_cause("preset id differs from presetSourceId")
        );
    }
    let design = refit(opened.design, preset.w, preset.h);
    check_design(&design, &preset)?;
    // shortcut: 열기~쓰기 사이에 들어온 자동 저장분은 재적용 결과로 덮인다, 화면이 재적용 중 자동 저장을 멈추지 않으면 다시 본다.
    let saved = store.save_design(id, &design, now, |meta| {
        meta.preset = preset;
        Ok(())
    })?;
    // 성공 뒤 undo.json 지움(F7-2 ②). 실패 = WARN, w·h 가 바뀐 경우에만 다음 열기 때 canvas 불일치로 "없음"(F7-4).
    // shortcut: 락이 풀린 사이 record_edit 가 쓴 새 undo 도 지워질 수 있다, 화면이 AI 수정 중 재적용을 막지 않게 되면 다시 본다.
    if saved.is_some() {
        if let Err(e) = store.remove_undo(&store.lock(), id) {
            log::warn!(target: "projects", "undo not removed after reapply id={:?} {}", id6(id), e.for_log());
        }
    }
    Ok(saved.map(|meta| Opened { meta, design }))
}

/// 저장된 프리셋 복사본이 될 값. 사용자가 고칠 칸이 없어 첫 오류를 원인으로 E_FORMAT(field preset).
pub(super) fn check_preset(p: &Preset) -> Result<(), AppError> {
    match validate_preset(p).first() {
        Some(invalid) => {
            Err(format_error("preset", "Preset").with_cause(format_args!("{invalid:?}")))
        }
        None => Ok(()),
    }
}

/// 시안 범위·canvas == 프리셋. 첫 오류를 원인으로 E_FORMAT(field L_FIELD_DESIGN).
pub(super) fn check_design(d: &Design, p: &Preset) -> Result<(), AppError> {
    match validate_design(d, p).first() {
        Some(invalid) => {
            Err(format_error("L_FIELD_DESIGN", "Design").with_cause(format_args!("{invalid:?}")))
        }
        None => Ok(()),
    }
}

pub(super) fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

/// RFC3339 로컬 오프셋(design-format F3).
pub(super) fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

pub(super) fn found<T>(v: &Option<T>) -> String {
    format!("found={}", v.is_some())
}

/// 로그용 id 앞 6자.
pub(super) fn id6(id: &str) -> String {
    id.chars().take(6).collect()
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
