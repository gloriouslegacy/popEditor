// jobs 명령: `jobs_generate`·`jobs_edit`(작업 ID 를 바로 돌려주고 진행은 Channel)·`jobs_cancel`(spec F5·F6·F7,
// s4-structure §3·s5-structure 결정 4). 경계 검사는 accept·accept_edit, 상태 읽기·CLI 실행은 spawn_blocking 에서 JobStore 락 밖으로.
use std::sync::Arc;

use popeditor_core::{validate_design, validate_preset, Design, Preset};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::value::RawValue;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use super::edit::{edit, EditRequest};
use super::events::JobEvent;
use super::generate::{Attached, ChoiceRequest, Run};
use super::lifecycle::{
    finish, gather, providers, run_job, spawn_job, Accepted, ProviderInputs, Slot,
};
use super::select::Providers;
use super::JobStore;
use crate::ai::model::{self, ModelChoice};
use crate::ai::run::ImageExt;
use crate::ai::{self, AuthKind};
use crate::assets::TmpAssets;
use crate::error::{AppError, ErrorCode};
use crate::logging;

/// 로그에 남기는 사용자 문자열 상한(char).
const LOG_CHARS: usize = 16;

/// 생성 요청(화면 → 백엔드). 시안 수 1..=4 는 generate 가 검사한다.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GenerateRequest {
    pub(super) preset_id: String,
    prompt: String,
    /// tmp 자산 키(`<sha256>.<ext>`).
    #[serde(default)]
    attachments: Vec<String>,
    pub(super) template_id: Option<String>,
    pub(super) count: usize,
    /// `"auto"` 또는 제공자 id.
    pub(super) provider: String,
    /// `"apiKey"` 만 허용("API 키로 재시도", 그 요청만).
    auth_override: Option<String>,
    /// 모델·추론 강도(이번 요청만). 없으면 실행 대상 제공자의 설정값.
    pub(super) choice: Option<ChoiceRequest>,
}

/// AI 대화 수정 요청(화면 → 백엔드, spec F7). 시안·프리셋은 화면이 넘기고 결과 저장도 화면 몫이다.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditJobRequest {
    /// 로그 상관용(`project=<앞 6자>`)으로만 쓴다. 형식은 프로젝트 id(소문자 16 hex).
    project_id: String,
    /// 바이트 상한 검사 뒤 accept_edit 가 파싱한다.
    preset: Box<RawValue>,
    design: Box<RawValue>,
    message: String,
    /// 선택 요소 id(시안에 있어야 한다).
    selected: Option<String>,
    /// 화면이 고른 제공자 id(자동 없음).
    provider: String,
    /// `"apiKey"` 만 허용(그 요청만).
    auth_override: Option<String>,
    /// 모델·추론 강도(이번 요청만, provider 와 같은 제공자만). 없으면 그 제공자의 설정값.
    choice: Option<ChoiceRequest>,
}

/// 경계 검사를 통과하고 자리를 잡은 수정 작업.
struct EditAccepted {
    slot: Slot,
    /// 앞뒤 공백을 뺀 문장.
    message: String,
    auth_override: Option<AuthKind>,
    choice: Option<ModelChoice>,
    preset: Preset,
    design: Design,
}

/// 생성 시작: 검사하고 자리를 잡은 뒤 작업 ID 를 바로 돌려준다. 진행·결과는 `on_event`
/// (started → [retrying] → done | failed | cancelled, 실행 전 실패는 failed 하나).
#[tauri::command]
pub(crate) async fn jobs_generate(
    app: AppHandle,
    request: GenerateRequest,
    on_event: Channel<JobEvent>,
) -> Result<String, AppError> {
    let (n, k) = (request.count, request.attachments.len());
    let ctx = format!(
        "provider={:?} count={n} attachments={k}",
        clip(&request.provider)
    );
    let tmp = app.state::<TmpAssets>();
    let job = match accept(&app.state::<JobStore>(), &request, &|k| from_tmp(&tmp, k)) {
        Ok(job) => job,
        Err(e) => {
            log::log!(target: "jobs", e.level(), "generate rejected {ctx} {}", e.for_log());
            return Err(e);
        }
    };
    let id = job.id.clone();
    {
        let _scope = logging::job_scope(&id);
        log::info!(target: "jobs", "generate accepted {ctx}");
    }
    let store = app.state::<JobStore>().inner().clone();
    let work = move |store: &JobStore, emit: &mut dyn FnMut(JobEvent)| {
        let inputs = gather(&app, &request);
        run_job(store, job, &request, inputs, &ai::run::run, emit);
    };
    spawn_job(store, id.clone(), "generate", on_event, work);
    Ok(id)
}

/// 수정 시작(spec F7): 검사하고 자리를 잡은 뒤 작업 ID 를 바로 돌려준다. 진행·결과는 `on_event`
/// (started → [retrying] → edited | failed | cancelled, 실행 전 실패는 failed 하나).
#[tauri::command]
pub(crate) async fn jobs_edit(
    app: AppHandle,
    request: EditJobRequest,
    on_event: Channel<JobEvent>,
) -> Result<String, AppError> {
    let ctx = format!(
        "provider={:?} project={:?} selected={}",
        clip(&request.provider),
        request.project_id.chars().take(6).collect::<String>(),
        request.selected.is_some()
    );
    let job = match accept_edit(&app.state::<JobStore>(), &request) {
        Ok(job) => job,
        Err(e) => {
            log::log!(target: "jobs", e.level(), "edit rejected {ctx} {}", e.for_log());
            return Err(e);
        }
    };
    let id = job.slot.id.clone();
    {
        let _scope = logging::job_scope(&id);
        log::info!(target: "jobs", "edit accepted {ctx}");
    }
    let store = app.state::<JobStore>().inner().clone();
    let work = move |store: &JobStore, emit: &mut dyn FnMut(JobEvent)| {
        let inputs = providers(&app);
        run_edit(store, job, &request, inputs, &ai::run::run, emit);
    };
    spawn_job(store, id.clone(), "edit", on_event, work);
    Ok(id)
}

/// 수정 작업 한 번(블로킹 스레드): 공용 `finish` 에 edit 실행을 넘긴다. 제공자 사용 불가는 edit 의 실행 전 판정(failed).
fn run_edit(
    store: &JobStore,
    job: EditAccepted,
    req: &EditJobRequest,
    inputs: ProviderInputs,
    run: &dyn Run,
    emit: &mut dyn FnMut(JobEvent),
) {
    let Slot { id, seed, cancel } = &job.slot;
    let work = |p: ProviderInputs, emit: &mut dyn FnMut(JobEvent)| {
        let providers = Providers {
            rows: &p.rows,
            order: &p.order,
            auth: &p.auth,
            keys: &p.keys,
        };
        let request = EditRequest {
            preset: &job.preset,
            design: &job.design,
            selected: req.selected.as_deref(),
            message: &job.message,
            provider: &req.provider,
            auth_override: job.auth_override,
            choices: p.choices,
            choice: job.choice,
            seed: *seed,
            cancel: Arc::clone(cancel),
        };
        let mut notify = |progress| emit(JobEvent::progress(id, progress));
        let result = edit(request, &providers, run, &mut notify);
        JobEvent::edited(result, &providers, job.auth_override)
    };
    finish(store, id, cancel, "edit", Ok(inputs), work, emit);
}

/// 취소 요청. 진행 중 작업이 그 ID 일 때만 플래그를 세우고, 결과는 그 작업 채널의 `cancelled`. 없는 ID 도 성공(이미 끝남).
#[tauri::command]
pub(crate) fn jobs_cancel(store: State<'_, JobStore>, job_id: String) -> Result<(), AppError> {
    if store.cancel(&job_id) {
        let _scope = logging::job_scope(&job_id);
        log::info!(target: "jobs", "cancel requested");
    } else {
        log::info!(target: "jobs", "cancel ignored, no running job id={:?}", clip(&job_id));
    }
    Ok(())
}

/// tmp 자산 키 → 첨부(없으면 None).
type Lookup<'a> = &'a dyn Fn(&str) -> Option<Attached>;

/// 검사 순서: 프롬프트(필수·1~2000자) → 첨부(최대 10개·키 형식·tmp 에 있음) → authOverride → 자리(동시 1개).
/// 어긋나면 작업을 만들지 않는다.
fn accept(store: &JobStore, req: &GenerateRequest, tmp: Lookup) -> Result<Accepted, AppError> {
    let prompt = text(
        "prompt",
        &req.prompt,
        popeditor_core::limits::get().prompt_max_chars,
    )?;
    let n = popeditor_core::limits::get().attachments_max;
    if req.attachments.len() > n {
        let n = n.to_string();
        let params = [("field", "attachments"), ("n", &*n)];
        return Err(AppError::new(ErrorCode::TooMany, &params));
    }
    let attachments = req.attachments.iter().map(|k| attached(k, tmp));
    let attachments = attachments.collect::<Result<_, _>>()?;
    let auth_override = auth_override(req.auth_override.as_deref())?;
    let Slot { id, seed, cancel } = Slot::take(store, "generate")?;
    Ok(Accepted {
        id,
        prompt: prompt.to_owned(),
        attachments,
        auth_override,
        seed,
        cancel,
    })
}

/// 수정 검사 순서: 문장(trim 1~editMessageMaxChars) → projectId 형식 → 제공자 id(알려진 id 만, auto 없음) →
/// authOverride → choice(provider 와 같음, 그 카탈로그 = generate 와 같은 `model::validate`) → 프리셋·시안 바이트 상한·
/// 파싱·검증 → 선택 요소 id(시안에 있음) → 자리(생성·수정 공용 동시 1개). 어긋나면 작업을 만들지 않는다(CLI 실행 없음).
fn accept_edit(store: &JobStore, req: &EditJobRequest) -> Result<EditAccepted, AppError> {
    let max = popeditor_core::limits::get().edit_message_max_chars;
    let message = text("message", &req.message, max)?;
    if !is_project_id(&req.project_id) {
        return Err(format_error("projectId", "0123456789abcdef"));
    }
    if !ai::PROVIDERS.iter().any(|p| p.spec().id == req.provider) {
        return Err(format_error("provider", "claude"));
    }
    let auth_override = auth_override(req.auth_override.as_deref())?;
    let choice = (req.choice.as_ref()).map(|c| match c.provider == req.provider {
        true => model::validate(&c.provider, c.model.as_deref(), c.effort.as_deref()),
        false => Err(format_error("provider", "claude")),
    });
    let choice = choice.transpose()?;
    let preset: Preset = parse("preset", "Preset", &req.preset)?;
    let design: Design = parse("design", "Design", &req.design)?;
    if let Some(bad) = validate_preset(&preset).first() {
        return Err(format_error("preset", "Preset").with_cause(format!("input {bad:?}")));
    }
    if let Some(bad) = validate_design(&design, &preset).first() {
        return Err(format_error("design", "Design").with_cause(format!("input {bad:?}")));
    }
    let elements = &design.elements;
    if let Some(sel) = &req.selected {
        if !elements.iter().any(|e| e.id == *sel) {
            let e = format_error("selected", "a1b2c3d4");
            return Err(e.with_cause(format!("selected not in design id={:?}", clip(sel))));
        }
    }
    Ok(EditAccepted {
        slot: Slot::take(store, "edit")?,
        message: message.to_owned(),
        auth_override,
        choice,
        preset,
        design,
    })
}

/// 프로젝트 id 형식(소문자 16 hex). projects `is_valid_id` 와 같은 규칙(jobs → projects 의존 금지라 복제).
fn is_project_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// 화면이 넘긴 JSON: 바이트 상한(projects design.json 과 같은 키)을 넘으면 파싱 전에 E_RANGE, 모양이 틀리면 E_FORMAT(원인에 serde 위치).
fn parse<T: DeserializeOwned>(field: &str, example: &str, raw: &RawValue) -> Result<T, AppError> {
    let len = raw.get().len();
    let max = popeditor_core::limits::get().design_file_max_bytes;
    if len > max {
        let max = max.to_string();
        let params = [("field", field), ("min", "1"), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params).with_cause(format!("bytes={len}")));
    }
    let bad =
        |e: serde_json::Error| format_error(field, example).with_cause(format!("input {e:?}"));
    serde_json::from_str(raw.get()).map_err(bad)
}

/// 사용자 문장: 앞뒤 공백을 뺀 뒤 비면 E_REQUIRED, 코드포인트 `max` 초과면 E_RANGE.
fn text<'a>(field: &str, s: &'a str, max: usize) -> Result<&'a str, AppError> {
    let s = s.trim();
    if s.is_empty() {
        return Err(AppError::new(ErrorCode::Required, &[("field", field)]));
    }
    if s.chars().count() > max {
        let max = max.to_string();
        let params = [("field", field), ("min", "1"), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params));
    }
    Ok(s)
}

/// `"apiKey"` 만 허용("API 키로 재시도", 그 요청만).
fn auth_override(value: Option<&str>) -> Result<Option<AuthKind>, AppError> {
    match value {
        None => Ok(None),
        Some("apiKey") => Ok(Some(AuthKind::ApiKey)),
        Some(_) => Err(format_error("authOverride", "apiKey")),
    }
}

/// 형식(`<sha256>.<ext>`)이 틀리거나 tmp 에 없으면 E_FORMAT(원인으로 구분).
fn attached(key: &str, tmp: Lookup) -> Result<Attached, AppError> {
    let bad = || format_error("attachments", "<sha256>.png");
    if !popeditor_core::asset_key::is_valid(key) {
        return Err(bad().with_cause("attachment key format"));
    }
    tmp(key).ok_or_else(|| bad().with_cause(format!("attachment not in tmp key={}", &key[..12])))
}

/// tmp 메타 조회 → 첨부(키 확장자로 ImageExt). 참고만(키 없음) PDF 는 여기 오지 않는다.
fn from_tmp(tmp: &TmpAssets, key: &str) -> Option<Attached> {
    let ext = ImageExt::parse(key.rsplit_once('.')?.1)?;
    let (info, source) = tmp.get(key)?;
    let key = key.to_owned();
    Some(Attached {
        key,
        info,
        source,
        ext,
    })
}

fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

/// 로그용 사용자 문자열 앞부분.
fn clip(s: &str) -> String {
    s.chars().take(LOG_CHARS).collect()
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
