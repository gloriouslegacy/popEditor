// jobs 작업 수명(s4-review §4 S2, F5·F7 공용): 자리 Slot·제공자 재료 providers·spawn_job(블로킹 스레드·
// 이벤트 송신·패닉 감시)·finish(마지막 이벤트 전 자리 비움·준비 중 취소). 생성 전용은 gather·run_job·execute.
// 경계 검사(accept)는 commands.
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
use crate::ai::conn::CONNS;
use crate::ai::keys::{self, KeyState};
use crate::ai::model::ModelChoice;
use crate::ai::{self, Board, StatusCache, StatusRow};
use crate::error::{AppError, ErrorCode};
use crate::settings::{Prefs, SettingsStore};
use crate::skills::{self, Picked, Place, SkillStore};
use crate::{logging, presets, templates};

/// 잡은 작업 자리(JobStore 동시 1개, 생성·수정 공용): 작업 ID(16hex)·시드·취소 플래그.
pub(super) struct Slot {
    pub(super) id: String,
    pub(super) seed: u64,
    pub(super) cancel: Arc<AtomicBool>,
}

impl Slot {
    /// 작업 ID 의 난수를 배정·요소 ID 시드로도 쓴다(비밀값 아님). 작업이 이미 있으면 E_TOO_MANY.
    pub(super) fn take(store: &JobStore, kind: &str) -> Result<Self, AppError> {
        let seed = getrandom::u64()
            .map_err(|e| ipc_error(kind).with_cause(format!("job id random err={e}")))?;
        let id = format!("{seed:016x}");
        let cancel = store.begin(&id)?;
        Ok(Self { id, seed, cancel })
    }
}

fn ipc_error(kind: &str) -> AppError {
    AppError::new(ErrorCode::Ipc, &[("cmd", &format!("jobs_{kind}"))])
}

/// 경계 검사를 통과하고 자리를 잡은 생성 작업.
pub(super) struct Accepted {
    pub(super) id: String,
    /// 앞뒤 공백을 뺀 프롬프트.
    pub(super) prompt: String,
    pub(super) attachments: Vec<Attached>,
    pub(super) seed: u64,
    pub(super) cancel: Arc<AtomicBool>,
}

/// 작업 하나가 읽어 둔 상태. 테스트는 직접 만든다(실제 저장소·키링·CLI 를 건드리지 않게).
pub(super) struct Inputs {
    pub(super) preset: Preset,
    /// 자동 배정 후보(템플릿을 직접 골랐으면 비움).
    pub(super) templates: Vec<Template>,
    pub(super) chosen: Option<Template>,
    pub(super) board: Board,
    /// 설정의 연결별 모델·강도.
    pub(super) choices: BTreeMap<String, ModelChoice>,
    /// 지시문 스킬 구역에 넣을 스킬(자동 → 칩 순).
    pub(super) skills: Vec<Picked>,
}

/// 제공자 재료(생성·수정 공용).
pub(super) struct ProviderInputs {
    pub(super) board: Board,
    /// 설정의 연결별 모델·강도(연결 7종).
    pub(super) choices: BTreeMap<String, ModelChoice>,
}

/// 없는 프리셋·템플릿 = E_REQUIRED. 스킬은 칩 판정·합계 상한(E_FORMAT·E_SKILL_TOTAL)까지 여기서 — 실패면
/// started 전 `failed`. 스킬 파일 읽기는 SkillStore 쓰기 락을 잡지 않는다. 제공자 재료는 `providers`.
pub(super) fn gather(
    app: &AppHandle,
    req: &GenerateRequest,
    skill_store: &SkillStore,
) -> Result<Inputs, AppError> {
    let required = |field| AppError::new(ErrorCode::Required, &[("field", field)]);
    let preset = presets::load(&app.state::<presets::PresetStore>(), &req.preset_id)?;
    let preset = preset.ok_or_else(|| required("L_FIELD_PRESET"))?;
    let store = app.state::<templates::TemplateStore>();
    let (templates, chosen) = match &req.template_id {
        Some(id) => {
            let chosen =
                templates::load(&store, id)?.ok_or_else(|| required("L_FIELD_TEMPLATE"))?;
            (Vec::new(), Some(chosen))
        }
        None => (templates::candidates(&store)?, None),
    };
    let settings = app.state::<SettingsStore>();
    let skills = skills::for_request(skill_store, &settings, Place::Generate, &req.skills)?;
    let p = providers(app);
    Ok(Inputs {
        preset,
        templates,
        chosen,
        board: p.board,
        choices: p.choices,
        skills,
    })
}

/// 상태 행은 캐시(자동 재확인 없음), 첫 확인 전이면 끝날 때까지 기다린다. 설정은 스냅샷이라 락 밖에서 읽는다.
/// 키 상태는 키링 항목이 있는 연결만 읽는다. '구독이 아닌 방식' 판별·로그인 세션은 아직 없어 비워 넘긴다
/// (settings `board_dto` 와 같은 입력, P17·P23).
pub(super) fn providers(app: &AppHandle) -> ProviderInputs {
    let prefs = app.state::<SettingsStore>().get();
    let cache = app.state::<StatusCache>();
    let rows = cache.snapshot().unwrap_or_else(|| {
        keys::start_once();
        cache.refresh()
    });
    let keys: BTreeMap<String, KeyState> = (CONNS.iter().filter(|c| c.key_target.is_some()))
        .map(|c| (c.id.to_owned(), key_state(c.id)))
        .collect();
    let choices = CONNS.iter().map(|c| (c.id.to_owned(), prefs.choice(c.id)));
    ProviderInputs {
        board: board_of(&prefs, &rows, &keys),
        choices: choices.collect(),
    }
}

/// 구독 우선순위는 저장 순서(`prefs.order`)가 아니라 고정 순서 claude → codex → agy(F22).
fn board_of(prefs: &Prefs, rows: &[StatusRow], keys: &BTreeMap<String, KeyState>) -> Board {
    ai::board(&ai::Inputs {
        rows: Some(rows),
        keys,
        non_sub: &[],
        logging_in: None,
        disabled: &prefs.disabled,
        order: ai::conn::sub_order(),
    })
}

/// 키 상태 조회 실패는 그 연결을 키 없음으로 본다(오류를 반환하지 않는 복구라 여기서 WARN + 원인).
fn key_state(id: &str) -> KeyState {
    keys::status(id).unwrap_or_else(|e| {
        log::warn!(target: "jobs", "key state unreadable, treated as missing provider={id} {}", e.for_log());
        KeyState::Missing
    })
}

/// 작업을 블로킹 스레드에서 돌리고(작업 줄은 `[j=<id>]`) 이벤트를 채널로 보낸다(생성·수정 공용, `run` 이 `finish` 를 부른다).
/// 스레드가 패닉하면 자리를 비우고 E_IPC `failed` 를 보낸다(join 패닉은 오류로).
pub(super) fn spawn_job(
    store: JobStore,
    id: String,
    kind: &'static str,
    channel: Channel<JobEvent>,
    run: impl FnOnce(&JobStore, &mut dyn FnMut(JobEvent)) + Send + 'static,
) {
    let (worker_store, worker_id, events) = (store.clone(), id.clone(), channel.clone());
    let worker = tauri::async_runtime::spawn_blocking(move || {
        let _scope = logging::job_scope(&worker_id);
        run(&worker_store, &mut |event| send(&channel, event));
    });
    tauri::async_runtime::spawn(async move {
        if let Err(e) = worker.await {
            store.end(&id);
            let _scope = logging::job_scope(&id);
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            let error = ipc_error(kind).with_cause(format!("task join failed panic={panic}"));
            log::log!(target: "jobs", error.level(), "{kind} finished event=failed {}", error.for_log());
            send(&events, failed(error));
        }
    });
}

/// 작업 한 번의 끝(블로킹 스레드, 생성·수정 공용). `ready` 는 준비(재료 읽기) 결과, `work` 는 결과 이벤트를 만든다
/// (진행 이벤트는 emit 으로 바로). 자리를 비운 뒤 마지막 이벤트를 보낸다(받자마자 다음 요청이 와도 거부되지 않게).
/// 시도마다의 종단 줄은 흐름 몫이라 끝 줄은 결과 종류만(INFO). 준비 실패만 여기서 원인과 함께 한 줄.
pub(super) fn finish<T>(
    store: &JobStore,
    id: &str,
    cancel: &AtomicBool,
    kind: &str,
    ready: Result<T, AppError>,
    work: impl FnOnce(T, &mut dyn FnMut(JobEvent)) -> JobEvent,
    emit: &mut dyn FnMut(JobEvent),
) {
    let started = Instant::now();
    let last = match ready {
        Ok(ready) => work(ready, emit),
        Err(error) => {
            log::log!(target: "jobs", error.level(), "{kind} inputs unreadable {}", error.for_log());
            // 읽는 동안 취소가 들어왔으면 화면에는 취소로 끝낸다.
            if cancel.load(Ordering::SeqCst) {
                JobEvent::Cancelled
            } else {
                failed(error)
            }
        }
    };
    store.end(id);
    let ms = started.elapsed().as_millis();
    log::info!(target: "jobs", "{kind} finished event={} ms={ms}", last.kind());
    emit(last);
}

/// 생성 작업 한 번(블로킹 스레드): 공용 `finish` 에 generate 실행을 넘긴다.
pub(super) fn run_job(
    store: &JobStore,
    job: Accepted,
    req: &GenerateRequest,
    inputs: Result<Inputs, AppError>,
    run: &dyn Run,
    emit: &mut dyn FnMut(JobEvent),
) {
    let work = |inputs, emit: &mut dyn FnMut(JobEvent)| execute(&job, req, inputs, run, emit);
    finish(store, &job.id, &job.cancel, "generate", inputs, work, emit);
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
        board: &inputs.board,
    };
    let request = Request {
        preset: &inputs.preset,
        templates: inputs.templates,
        chosen: inputs.chosen,
        count: req.count,
        prompt: &job.prompt,
        attachments: &job.attachments,
        provider: &req.provider,
        choices: inputs.choices,
        choice: req.choice.as_ref(),
        skills: &inputs.skills,
        seed: job.seed,
        cancel: Arc::clone(&job.cancel),
    };
    let mut notify = |p| emit(JobEvent::progress(&job.id, p));
    let result = generate(request, &providers, run, &mut notify);
    let preset = inputs.preset;
    JobEvent::finished(result, req.count, preset, &providers)
}

fn failed(error: AppError) -> JobEvent {
    JobEvent::Failed {
        error,
        retry_other: None,
    }
}

/// 화면이 닫혀 채널이 끊기면 보낼 곳이 없다. 반환할 자리가 없는 경로라 WARN 한 줄(작업은 끝까지 간다).
fn send(channel: &Channel<JobEvent>, event: JobEvent) {
    let kind = event.kind();
    if let Err(e) = channel.send(event) {
        log::warn!(target: "jobs", "event send failed event={kind} err={e}");
    }
}

#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;
