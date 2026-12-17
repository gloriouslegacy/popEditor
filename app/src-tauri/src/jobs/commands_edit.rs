// jobs_edit 명령(spec F7, s5-structure 결정 4): 작업 ID 를 바로 돌려주고 진행은 Channel. 경계 검사는 accept_edit,
// CLI 실행은 spawn_blocking 에서 JobStore 락 밖으로. 공용 경계 도우미(text·chips·format_error·clip)는 commands.
use std::sync::Arc;

use popeditor_core::{validate_design, validate_preset, Design, Preset};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::value::RawValue;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use super::commands::{chips, clip, format_error, text};
use super::edit::{edit, EditRequest};
use super::events::JobEvent;
use super::generate::{ChoiceRequest, Run};
use super::lifecycle::{finish, providers, spawn_job, ProviderInputs, Slot};
use super::select::Providers;
use super::JobStore;
use crate::ai;
use crate::ai::conn::CONNS;
use crate::ai::model::{self, ModelChoice};
use crate::ai::usage::UsageCache;
use crate::error::{AppError, ErrorCode};
use crate::logging;
use crate::settings::SettingsStore;
use crate::skills::{self, Picked, Place, SkillStore};

/// AI 대화 수정 요청(화면 → 백엔드, spec F7). 시안·프리셋은 화면이 넘기고 결과 저장도 화면 몫이다.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EditJobRequest {
    /// 로그 상관용(`project=<앞 6자>`)으로만 쓴다. 형식은 프로젝트 id(소문자 16 hex).
    pub(super) project_id: String,
    /// 바이트 상한 검사 뒤 accept_edit 가 파싱한다.
    pub(super) preset: Box<RawValue>,
    pub(super) design: Box<RawValue>,
    pub(super) message: String,
    /// 선택 요소 id(시안에 있어야 한다).
    pub(super) selected: Option<String>,
    /// 화면이 고른 연결 id(자동 없음).
    pub(super) provider: String,
    /// 모델·추론 강도(이번 요청만, provider 와 같은 제공자만). 없으면 그 제공자의 설정값.
    pub(super) choice: Option<ChoiceRequest>,
    /// 칩으로 고른 스킬 이름(고른 순). 넣을지는 작업 스레드의 `skills::for_request` 가 정한다.
    #[serde(default)]
    pub(super) skills: Vec<String>,
}

/// 경계 검사를 통과하고 자리를 잡은 수정 작업.
pub(super) struct EditAccepted {
    pub(super) slot: Slot,
    /// 앞뒤 공백을 뺀 문장.
    pub(super) message: String,
    pub(super) choice: Option<ModelChoice>,
    pub(super) preset: Preset,
    pub(super) design: Design,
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
        "provider={:?} project={:?} selected={} skills={}",
        clip(&request.provider),
        request.project_id.chars().take(6).collect::<String>(),
        request.selected.is_some(),
        request.skills.len()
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
        let (skill_store, settings) = (app.state::<SkillStore>(), app.state::<SettingsStore>());
        let picked = skills::for_request(&skill_store, &settings, Place::Edit, &request.skills);
        let inputs = picked.map(|skills| (providers(&app), skills));
        let usage = app.state::<UsageCache>();
        let mut emit = |e: JobEvent| {
            e.resume_usage(&usage);
            emit(e)
        };
        run_edit(store, job, &request, inputs, &ai::run::run, &mut emit);
    };
    spawn_job(store, id.clone(), "edit", on_event, work);
    Ok(id)
}

/// 수정 작업 한 번(블로킹 스레드): 공용 `finish` 에 edit 실행을 넘긴다. `inputs` 는 제공자 재료와 고른 스킬 —
/// 스킬 판정 실패(E_FORMAT·E_SKILL_TOTAL)는 started 전 failed. 제공자 사용 불가는 edit 의 실행 전 판정(failed).
pub(super) fn run_edit(
    store: &JobStore,
    job: EditAccepted,
    req: &EditJobRequest,
    inputs: Result<(ProviderInputs, Vec<Picked>), AppError>,
    run: &dyn Run,
    emit: &mut dyn FnMut(JobEvent),
) {
    let Slot { id, seed, cancel } = &job.slot;
    let work = |(p, skills): (ProviderInputs, Vec<Picked>), emit: &mut dyn FnMut(JobEvent)| {
        let providers = Providers { board: &p.board };
        let request = EditRequest {
            preset: &job.preset,
            design: &job.design,
            selected: req.selected.as_deref(),
            message: &job.message,
            provider: &req.provider,
            choices: p.choices,
            choice: job.choice,
            skills: &skills,
            seed: *seed,
            cancel: Arc::clone(cancel),
        };
        let mut notify = |progress| emit(JobEvent::progress(id, progress));
        let result = edit(request, &providers, run, &mut notify);
        JobEvent::edited(result, &providers)
    };
    finish(store, id, cancel, "edit", inputs, work, emit);
}

/// 수정 검사 순서: 문장(trim 1~editMessageMaxChars) → projectId 형식 → 연결 id(연결 표에 있는 id 만, auto 없음) →
/// choice(provider 와 같음, 그 카탈로그 = generate 와 같은 `model::validate`) → 프리셋·시안 바이트 상한·
/// 파싱·검증 → 선택 요소 id(시안에 있음) → 스킬 칩(개수·이름 길이) → 자리(생성·수정 공용 동시 1개).
/// 어긋나면 작업을 만들지 않는다(CLI 실행 없음).
pub(super) fn accept_edit(
    store: &JobStore,
    req: &EditJobRequest,
) -> Result<EditAccepted, AppError> {
    let max = popeditor_core::limits::get().edit_message_max_chars;
    let message = text("message", &req.message, max)?;
    if !is_project_id(&req.project_id) {
        return Err(format_error("projectId", "0123456789abcdef"));
    }
    if !CONNS.iter().any(|c| c.id == req.provider) {
        return Err(format_error("provider", "claude"));
    }
    let choice = (req.choice.as_ref()).map(|c| match c.provider == req.provider {
        true => model::validate(&c.provider, c.model.as_deref(), c.effort.as_deref()),
        false => Err(format_error("provider", "claude")),
    });
    let choice = choice.transpose()?;
    let preset: Preset = parse("preset", "Preset", &req.preset)?;
    let design: Design = parse("L_FIELD_DESIGN", "Design", &req.design)?;
    if let Some(bad) = validate_preset(&preset).first() {
        return Err(format_error("preset", "Preset").with_cause(format!("input {bad:?}")));
    }
    if let Some(bad) = validate_design(&design, &preset).first() {
        let e = format_error("L_FIELD_DESIGN", "Design");
        return Err(e.with_cause(format!("input {bad:?}")));
    }
    let elements = &design.elements;
    if let Some(sel) = &req.selected {
        if !elements.iter().any(|e| e.id == *sel) {
            let e = format_error("selected", "a1b2c3d4");
            return Err(e.with_cause(format!("selected not in design id={:?}", clip(sel))));
        }
    }
    chips(&req.skills)?;
    Ok(EditAccepted {
        slot: Slot::take(store, "edit")?,
        message: message.to_owned(),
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

#[cfg(test)]
#[path = "skills_edit_tests.rs"]
mod skills_tests;
