// projects 명령: 생성·자동 저장·이름 변경·최신 프리셋 재적용(명세 F10, s4 §6). 입력 사전 검사와 core 오류 → E_ 코드는
// 여기서, 파일 일은 store. 명령은 async + spawn_blocking(파일 I/O·자산 복사가 async 런타임을 막지 않게, 락은 store 안에서만).
use std::sync::OnceLock;
use std::time::Instant;

use log::Level;
use popeditor_core::migrate::Format;
use popeditor_core::{
    refit, validate_design, validate_file_safe_name, validate_preset, AssetInfo, Design,
    ElementKind, Preset, ProjectMeta,
};
use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::store::{Opened, ProjectStore};
use crate::error::{AppError, ErrorCode};
use crate::storage::AssetKey;

const LIMITS_JSON: &str = include_str!("../../../shared/limits.json");
/// 이름 기본값 = 프롬프트 앞 20자, 쓸 수 없으면 이 이름.
const DEFAULT_NAME_CHARS: usize = 20;
const DEFAULT_NAME: &str = "새 프로젝트";
/// 첨부 파일 이름·MIME·templateId·provider 의 사전 검사 상한(char).
const FIELD_MAX_CHARS: usize = 255;

/// 프로젝트 생성 요청(시안 카드 선택 → 화면이 jobs 결과·프리셋에서 모아 보냄). 백엔드가 core 로 다시 검증한다.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateRequest {
    /// 시안을 만든 프리셋(복사본으로 저장, id = presetSourceId).
    preset: Preset,
    design: Design,
    /// 첨부 순서대로. 키는 tmp 자산 키.
    #[serde(default)]
    attachments: Vec<Attachment>,
    template_id: Option<String>,
    provider: Option<String>,
    /// 이름 기본값의 원천.
    prompt: String,
}

/// 첨부 하나: tmp 자산 키 + 원래 파일 정보(`{key, name, mime, w, h}`).
#[derive(Deserialize)]
pub(crate) struct Attachment {
    key: String,
    #[serde(flatten)]
    info: AssetInfo,
}

/// 시안 카드 선택 → 새 프로젝트(새 id). tmp 의 첨부 전부와 presets/assets 의 시안이 쓰는 프리셋 로고를 프로젝트 폴더로 복사한다.
#[tauri::command]
pub(crate) async fn projects_create(
    app: AppHandle,
    request: CreateRequest,
) -> Result<ProjectMeta, AppError> {
    let ctx = format!("attachments={}", request.attachments.len());
    let run = move |s: &ProjectStore| create(s, request, &now());
    blocking(app, "create", Level::Info, ctx, run, |m| {
        format!("id={:?}", id6(&m.id))
    })
    .await
}

/// 자동 저장. 시안을 그 프로젝트의 프리셋 복사본으로 검사한다. 없는 id·형식 밖 id = null.
#[tauri::command]
pub(crate) async fn projects_save_design(
    app: AppHandle,
    id: String,
    design: Design,
) -> Result<Option<ProjectMeta>, AppError> {
    let ctx = format!("id={:?}", id6(&id));
    let run = move |s: &ProjectStore| save_design(s, &id, &design, &now());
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

/// 검사 순서: 프롬프트 길이·첨부 개수·키·글자 수 → 프리셋 → 시안(canvas == 프리셋 포함) → 이미지 src 가 첨부 또는
/// 프리셋 로고 → 저장(첨부 tmp·로고 presets/assets 복사 → design.json → project.json → 폴더 rename). 어긋나면 폴더를 만들지 않는다.
fn create(store: &ProjectStore, req: CreateRequest, now: &str) -> Result<ProjectMeta, AppError> {
    let attachments = precheck(&req)?;
    let logos = logo_keys(&req, &attachments)?;
    let meta = ProjectMeta {
        v: ProjectMeta::STEPS.len() as u32 + 1,
        id: String::new(), // store 가 새 id 를 붙인다
        name: default_name(&req.prompt),
        created_at: now.to_owned(),
        updated_at: now.to_owned(),
        preset_source_id: req.preset.id.clone(),
        preset: req.preset,
        template_id: req.template_id,
        last_provider: req.provider,
        attachments: req.attachments.iter().map(|a| a.key.clone()).collect(),
        // shortcut: 로고는 assets/ 로 복사하지만 원래 파일 정보가 요청에 없어 assets 맵에 넣지 않는다, 로고 정보 원천이 정해지면 추가.
        assets: req
            .attachments
            .into_iter()
            .map(|a| (a.key, a.info))
            .collect(),
    };
    store.create(meta, &req.design, &attachments, &logos)
}

/// 개수·길이 사전 검사. 통과하면 첨부 자산 키(순서대로, 중복 없음).
fn precheck(req: &CreateRequest) -> Result<Vec<AssetKey>, AppError> {
    let max = limit("promptMaxChars");
    if req.prompt.chars().count() > max {
        let max = max.to_string();
        let params = [("field", "prompt"), ("min", "0"), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params));
    }
    let n = limit("attachmentsMax");
    if req.attachments.len() > n {
        let n = n.to_string();
        let params = [("field", "attachments"), ("n", &*n)];
        return Err(AppError::new(ErrorCode::TooMany, &params));
    }
    let mut keys: Vec<AssetKey> = Vec::new();
    for a in &req.attachments {
        let long = [&a.info.name, &a.info.mime].iter().any(|s| too_long(s));
        match AssetKey::parse(&a.key) {
            Some(k) if !long && !keys.contains(&k) => keys.push(k),
            _ => {
                let cause = "attachment key format, duplicate key or long name/mime";
                return Err(format_error("attachments", "<sha256>.png").with_cause(cause));
            }
        }
    }
    let optional = [
        ("templateId", "builtin-sale-portrait", &req.template_id),
        ("provider", "claude", &req.provider),
    ];
    if let Some((field, example, _)) = optional
        .iter()
        .find(|(.., v)| v.as_deref().is_some_and(too_long))
    {
        return Err(format_error(field, example).with_cause("too long"));
    }
    Ok(keys)
}

/// 프리셋·시안 검사 뒤 presets/assets 에서 복사할 키: 시안이 쓰는 프리셋 로고(첨부와 같은 키는 첨부로 복사).
/// 그 밖의 이미지 src = E_FORMAT(design).
fn logo_keys(req: &CreateRequest, attachments: &[AssetKey]) -> Result<Vec<AssetKey>, AppError> {
    check_preset(&req.preset)?;
    check_design(&req.design, &req.preset)?;
    let srcs = req.design.elements.iter().filter_map(|e| match &e.kind {
        ElementKind::Image(i) => i.src.as_deref(),
        _ => None,
    });
    let mut keys: Vec<AssetKey> = Vec::new();
    for src in srcs {
        if attachments.iter().chain(&keys).any(|k| k.as_str() == src) {
            continue;
        }
        if !req.preset.brand.logos.iter().any(|l| l == src) {
            let cause = format!(
                "image src is neither attachment nor preset logo key={}",
                &src[..12]
            );
            return Err(format_error("design", "Design").with_cause(cause));
        }
        keys.push(AssetKey::parse(src).expect("validate_design checked src key format"));
    }
    Ok(keys)
}

fn save_design(
    store: &ProjectStore,
    id: &str,
    design: &Design,
    now: &str,
) -> Result<Option<ProjectMeta>, AppError> {
    store.save_design(id, design, now, |meta| check_design(design, &meta.preset))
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
    let max = limit("projectNameMaxChars");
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

/// 프리셋 검사 → 원래 프리셋(presetSourceId)인지 → 균일 맞춤 → 시안 검사 → design.json 먼저, project.json 나중.
fn reapply(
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
    Ok(saved.map(|meta| Opened { meta, design }))
}

/// 프롬프트 앞 20자(trim, 파일명에 못 쓰는 글자는 `_`). 비거나 그래도 쓸 수 없으면(예약 이름·끝 점) "새 프로젝트".
fn default_name(prompt: &str) -> String {
    let unsafe_char = |c: char| {
        let one = c.encode_utf8(&mut [0; 4]).to_owned();
        !matches!(c, '.' | ' ') && !validate_file_safe_name("name", &one).is_empty()
    };
    let head = prompt.trim().chars().take(DEFAULT_NAME_CHARS);
    let name: String = head.map(|c| if unsafe_char(c) { '_' } else { c }).collect();
    let name = name.trim();
    if name.is_empty() || !validate_file_safe_name("name", name).is_empty() {
        return DEFAULT_NAME.to_owned();
    }
    name.to_owned()
}

/// 저장된 프리셋 복사본이 될 값. 사용자가 고칠 칸이 없어 첫 오류를 원인으로 E_FORMAT(field preset).
fn check_preset(p: &Preset) -> Result<(), AppError> {
    match validate_preset(p).first() {
        Some(invalid) => {
            Err(format_error("preset", "Preset").with_cause(format_args!("{invalid:?}")))
        }
        None => Ok(()),
    }
}

/// 시안 범위·canvas == 프리셋. 첫 오류를 원인으로 E_FORMAT(field design).
pub(super) fn check_design(d: &Design, p: &Preset) -> Result<(), AppError> {
    match validate_design(d, p).first() {
        Some(invalid) => {
            Err(format_error("design", "Design").with_cause(format_args!("{invalid:?}")))
        }
        None => Ok(()),
    }
}

fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

fn too_long(s: &str) -> bool {
    s.chars().count() > FIELD_MAX_CHARS
}

/// RFC3339 로컬 오프셋(design-format F3).
fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

pub(super) fn found<T>(v: &Option<T>) -> String {
    format!("found={}", v.is_some())
}

/// 로그용 id 앞 6자.
pub(super) fn id6(id: &str) -> String {
    id.chars().take(6).collect()
}

/// limits.json 의 정수 상한(이름·프롬프트 글자 수·첨부 개수).
fn limit(key: &str) -> usize {
    static LIMITS: OnceLock<Value> = OnceLock::new();
    let limits = LIMITS
        .get_or_init(|| serde_json::from_str(LIMITS_JSON).expect("embedded limits.json parses"));
    limits[key]
        .as_u64()
        .expect("limits.json key is a non-negative integer") as usize
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
