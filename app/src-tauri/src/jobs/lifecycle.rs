// jobs 작업 수명: 자리를 잡은 작업·제공자 재료 읽기·generate 실행·이벤트 송신·끝 줄(s4-review §4 S2, F5·F7 공용).
// 경계 검사(accept)와 생성 재료는 commands.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use popeditor_core::{Preset, Template};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use super::commands::GenerateRequest;
use super::events::JobEvent;
use super::generate::{generate, Attached, Request, Run};
use super::select::Providers;
use super::JobStore;
use crate::ai::keys::{self, KeyState};
use crate::ai::model::ModelChoice;
use crate::ai::{self, AuthKind, StatusCache, StatusRow};
use crate::error::{AppError, ErrorCode};
use crate::settings::{AuthMode, SettingsStore};
use crate::{presets, templates};

/// 경계 검사를 통과하고 자리를 잡은 작업.
pub(super) struct Accepted {
    pub(super) id: String,
    /// 앞뒤 공백을 뺀 프롬프트.
    pub(super) prompt: String,
    pub(super) attachments: Vec<Attached>,
    pub(super) auth_override: Option<AuthKind>,
    pub(super) seed: u64,
    pub(super) cancel: Arc<AtomicBool>,
}

/// 작업 하나가 읽어 둔 상태. 테스트는 직접 만든다(실제 저장소·키링·CLI 를 건드리지 않게).
pub(super) struct Inputs {
    pub(super) preset: Preset,
    /// 자동 배정 후보(템플릿을 직접 골랐으면 비움).
    pub(super) templates: Vec<Template>,
    pub(super) chosen: Option<Template>,
    pub(super) rows: Vec<StatusRow>,
    pub(super) order: Vec<String>,
    pub(super) auth: BTreeMap<String, AuthKind>,
    pub(super) keys: BTreeMap<String, KeyState>,
    /// 설정의 제공자별 모델·강도.
    pub(super) choices: BTreeMap<String, ModelChoice>,
}

/// 없는 프리셋·템플릿 = E_REQUIRED. 상태 행은 캐시(자동 재확인 없음), 첫 확인 전이면 끝날 때까지 기다린다.
pub(super) fn gather(app: &AppHandle, req: &GenerateRequest) -> Result<Inputs, AppError> {
    let required = |field| AppError::new(ErrorCode::Required, &[("field", field)]);
    let preset = presets::load(&app.state::<presets::PresetStore>(), &req.preset_id)?;
    let preset = preset.ok_or_else(|| required("preset"))?;
    let store = app.state::<templates::TemplateStore>();
    let (templates, chosen) = match &req.template_id {
        Some(id) => {
            let chosen = templates::load(&store, id)?.ok_or_else(|| required("template"))?;
            (Vec::new(), Some(chosen))
        }
        None => (templates::candidates(&store)?, None),
    };
    let prefs = app.state::<SettingsStore>().get();
    let cache = app.state::<StatusCache>();
    let rows = cache.snapshot().unwrap_or_else(|| {
        keys::start_once();
        cache.refresh()
    });
    let auth = prefs.auth.iter().map(|(id, mode)| {
        let kind = match mode {
            AuthMode::Account => AuthKind::Account,
            AuthMode::ApiKey => AuthKind::ApiKey,
        };
        (id.clone(), kind)
    });
    let ids = ai::PROVIDERS.iter().map(|p| p.spec().id);
    Ok(Inputs {
        preset,
        templates,
        chosen,
        rows,
        order: prefs.order.clone(),
        auth: auth.collect(),
        keys: ids
            .clone()
            .map(|id| (id.to_owned(), key_state(id)))
            .collect(),
        choices: ids.map(|id| (id.to_owned(), prefs.choice(id))).collect(),
    })
}

/// 키 상태 조회 실패는 그 제공자를 키 없음으로 본다(오류를 반환하지 않는 복구라 여기서 WARN + 원인).
fn key_state(id: &str) -> KeyState {
    keys::status(id).unwrap_or_else(|e| {
        log::warn!(target: "jobs", "key state unreadable, treated as missing provider={id} {}", e.for_log());
        KeyState::Missing
    })
}

/// 작업 한 번(블로킹 스레드). 자리를 비운 뒤 마지막 이벤트를 보낸다(받자마자 다음 요청이 와도 거부되지 않게).
/// 시도마다의 종단 줄은 generate 몫이라 끝 줄은 결과 종류만(INFO). 상태 읽기 실패만 여기서 원인과 함께 한 줄.
pub(super) fn run_job(
    store: &JobStore,
    job: Accepted,
    req: &GenerateRequest,
    inputs: Result<Inputs, AppError>,
    run: &dyn Run,
    emit: &mut dyn FnMut(JobEvent),
) {
    let started = Instant::now();
    let last = match inputs {
        Ok(inputs) => execute(&job, req, inputs, run, emit),
        Err(error) => {
            log::log!(target: "jobs", error.level(), "generate inputs unreadable {}", error.for_log());
            // 읽는 동안 취소가 들어왔으면 화면에는 취소로 끝낸다.
            if job.cancel.load(Ordering::SeqCst) {
                JobEvent::Cancelled
            } else {
                failed(error)
            }
        }
    };
    store.end(&job.id);
    let ms = started.elapsed().as_millis();
    log::info!(target: "jobs", "generate finished event={} ms={ms}", last.kind());
    emit(last);
}

/// generate 한 번: 진행 알림은 바로 이벤트로, 결과는 마지막 이벤트로 돌려준다.
fn execute(
    job: &Accepted,
    req: &GenerateRequest,
    inputs: Inputs,
    run: &dyn Run,
    emit: &mut dyn FnMut(JobEvent),
) -> JobEvent {
    let providers = Providers {
        rows: &inputs.rows,
        order: &inputs.order,
        auth: &inputs.auth,
        keys: &inputs.keys,
    };
    let request = Request {
        preset: &inputs.preset,
        templates: inputs.templates,
        chosen: inputs.chosen,
        count: req.count,
        prompt: &job.prompt,
        attachments: &job.attachments,
        provider: &req.provider,
        auth_override: job.auth_override,
        choices: inputs.choices,
        choice: req.choice.as_ref(),
        seed: job.seed,
        cancel: Arc::clone(&job.cancel),
    };
    let mut notify = |p| emit(JobEvent::progress(&job.id, p));
    let result = generate(request, &providers, run, &mut notify);
    let preset = inputs.preset;
    JobEvent::finished(result, req.count, preset, &providers, job.auth_override)
}

pub(super) fn failed(error: AppError) -> JobEvent {
    JobEvent::Failed {
        error,
        retry_other: None,
        retry_key: false,
    }
}

/// 화면이 닫혀 채널이 끊기면 보낼 곳이 없다. 반환할 자리가 없는 경로라 WARN 한 줄(작업은 끝까지 간다).
pub(super) fn send(channel: &Channel<JobEvent>, event: JobEvent) {
    let kind = event.kind();
    if let Err(e) = channel.send(event) {
        log::warn!(target: "jobs", "event send failed event={kind} err={e}");
    }
}
