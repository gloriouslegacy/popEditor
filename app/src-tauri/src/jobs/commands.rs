// jobs 명령: `jobs_generate`(작업 ID 를 바로 돌려주고 진행은 Channel)·`jobs_cancel`(spec F5·F6, s4-structure §3).
// 경계 검사는 accept, 상태 읽기·CLI 실행은 spawn_blocking 에서 JobStore 락 밖으로.
use serde::Deserialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

pub(crate) use super::commands_edit::*; // jobs_edit(+ tauri 명령 매크로)
use super::events::JobEvent;
use super::generate::{Attached, ChoiceRequest};
use super::lifecycle::{gather, run_job, spawn_job, Accepted, Slot};
use super::JobStore;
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

/// 사용자 문장: 앞뒤 공백을 뺀 뒤 비면 E_REQUIRED, 코드포인트 `max` 초과면 E_RANGE.
pub(super) fn text<'a>(field: &str, s: &'a str, max: usize) -> Result<&'a str, AppError> {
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
pub(super) fn auth_override(value: Option<&str>) -> Result<Option<AuthKind>, AppError> {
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

pub(super) fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

/// 로그용 사용자 문자열 앞부분.
pub(super) fn clip(s: &str) -> String {
    s.chars().take(LOG_CHARS).collect()
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
