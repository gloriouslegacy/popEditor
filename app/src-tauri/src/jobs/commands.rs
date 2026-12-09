// jobs 명령: `jobs_generate`(작업 ID 를 바로 돌려주고 진행은 Channel)·`jobs_cancel`(spec F5·F6, s4-structure §3).
// 경계 검사는 accept 한 곳, 상태 읽기·CLI 실행은 spawn_blocking 에서 JobStore 락 밖으로.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use popeditor_core::{Preset, Template};
use serde::Deserialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use super::events::JobEvent;
use super::generate::{generate, limit, Attached, ChoiceRequest, Request, Run};
use super::select::Providers;
use super::JobStore;
use crate::ai::keys::{self, KeyState};
use crate::ai::model::ModelChoice;
use crate::ai::run::ImageExt;
use crate::ai::{self, AuthKind, StatusCache, StatusRow};
use crate::assets::TmpAssets;
use crate::error::{AppError, ErrorCode};
use crate::settings::{AuthMode, SettingsStore};
use crate::{logging, presets, templates};

/// 로그에 남기는 사용자 문자열 상한(char).
const LOG_CHARS: usize = 16;

/// 생성 요청(화면 → 백엔드). 시안 수 1..=4 는 generate 가 검사한다.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GenerateRequest {
    preset_id: String,
    prompt: String,
    /// tmp 자산 키(`<sha256>.<ext>`).
    #[serde(default)]
    attachments: Vec<String>,
    template_id: Option<String>,
    count: usize,
    /// `"auto"` 또는 제공자 id.
    provider: String,
    /// `"apiKey"` 만 허용("API 키로 재시도", 그 요청만).
    auth_override: Option<String>,
    /// 모델·추론 강도(이번 요청만). 없으면 실행 대상 제공자의 설정값.
    choice: Option<ChoiceRequest>,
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
    let events = on_event.clone();
    let handle = app.clone();
    let worker = tauri::async_runtime::spawn_blocking(move || {
        let _scope = logging::job_scope(&job.id);
        let inputs = gather(&handle, &request);
        let mut emit = |event| send(&on_event, event);
        let store = handle.state::<JobStore>();
        run_job(&store, job, &request, inputs, &ai::run::run, &mut emit);
    });
    let watched = id.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = worker.await {
            // 작업 스레드 패닉: 자리를 비우고 화면에 실패를 보낸다(join 패닉은 오류로).
            app.state::<JobStore>().end(&watched);
            let _scope = logging::job_scope(&watched);
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            let error = AppError::new(ErrorCode::Ipc, &[("cmd", "jobs_generate")])
                .with_cause(format!("task join failed panic={panic}"));
            log::log!(target: "jobs", error.level(), "generate finished event=failed {}", error.for_log());
            send(&events, failed(error));
        }
    });
    Ok(id)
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

/// 경계 검사를 통과하고 자리를 잡은 작업.
struct Accepted {
    id: String,
    /// 앞뒤 공백을 뺀 프롬프트.
    prompt: String,
    attachments: Vec<Attached>,
    auth_override: Option<AuthKind>,
    seed: u64,
    cancel: Arc<AtomicBool>,
}

/// tmp 자산 키 → 첨부(없으면 None).
type Lookup<'a> = &'a dyn Fn(&str) -> Option<Attached>;

/// 검사 순서: 프롬프트(필수·1~2000자) → 첨부(최대 10개·키 형식·tmp 에 있음) → authOverride → 자리(동시 1개).
/// 어긋나면 작업을 만들지 않는다.
fn accept(store: &JobStore, req: &GenerateRequest, tmp: Lookup) -> Result<Accepted, AppError> {
    let prompt = req.prompt.trim();
    if prompt.is_empty() {
        return Err(AppError::new(ErrorCode::Required, &[("field", "prompt")]));
    }
    let max = limit("promptMaxChars");
    if prompt.chars().count() > max {
        let max = max.to_string();
        let params = [("field", "prompt"), ("min", "1"), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params));
    }
    let n = limit("attachmentsMax");
    if req.attachments.len() > n {
        let n = n.to_string();
        let params = [("field", "attachments"), ("n", &*n)];
        return Err(AppError::new(ErrorCode::TooMany, &params));
    }
    let attachments = req.attachments.iter().map(|k| attached(k, tmp));
    let attachments = attachments.collect::<Result<_, _>>()?;
    let auth_override = match req.auth_override.as_deref() {
        None => None,
        Some("apiKey") => Some(AuthKind::ApiKey),
        Some(_) => return Err(format_error("authOverride", "apiKey")),
    };
    // 작업 ID 의 난수를 배정·요소 ID 시드로도 쓴다(비밀값 아님).
    let seed = getrandom::u64().map_err(|e| {
        let error = AppError::new(ErrorCode::Ipc, &[("cmd", "jobs_generate")]);
        error.with_cause(format!("job id random err={e}"))
    })?;
    let id = format!("{seed:016x}");
    let cancel = store.begin(&id)?;
    Ok(Accepted {
        id,
        prompt: prompt.to_owned(),
        attachments,
        auth_override,
        seed,
        cancel,
    })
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

/// 작업 하나가 읽어 둔 상태. 테스트는 직접 만든다(실제 저장소·키링·CLI 를 건드리지 않게).
struct Inputs {
    preset: Preset,
    /// 자동 배정 후보(템플릿을 직접 골랐으면 비움).
    templates: Vec<Template>,
    chosen: Option<Template>,
    rows: Vec<StatusRow>,
    order: Vec<String>,
    auth: BTreeMap<String, AuthKind>,
    keys: BTreeMap<String, KeyState>,
    /// 설정의 제공자별 모델·강도.
    choices: BTreeMap<String, ModelChoice>,
}

/// 없는 프리셋·템플릿 = E_REQUIRED. 상태 행은 캐시(자동 재확인 없음), 첫 확인 전이면 끝날 때까지 기다린다.
fn gather(app: &AppHandle, req: &GenerateRequest) -> Result<Inputs, AppError> {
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
fn run_job(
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

fn failed(error: AppError) -> JobEvent {
    JobEvent::Failed {
        error,
        retry_other: None,
        retry_key: false,
    }
}

/// 화면이 닫혀 채널이 끊기면 보낼 곳이 없다. 반환할 자리가 없는 경로라 WARN 한 줄(작업은 끝까지 간다).
fn send(channel: &Channel<JobEvent>, event: JobEvent) {
    let kind = event.kind();
    if let Err(e) = channel.send(event) {
        log::warn!(target: "jobs", "event send failed event={kind} err={e}");
    }
}

/// 로그용 사용자 문자열 앞부분.
fn clip(s: &str) -> String {
    s.chars().take(LOG_CHARS).collect()
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
