// jobs generate: 시안 생성 흐름(spec F5·F6, s4-structure §3). 선택 → 배정 → 프롬프트 → Run → 정규화(from_ai → apply_brand
// → conform → validate_design → 경고, normalize.rs) → 형식 오류 1회 재요청(attempts) → 일부 성공 M/N. 작업의 종단: 시도마다 `jobs:` 한 줄(D6-1).
use std::sync::{atomic::AtomicBool, Arc};
use std::{collections::BTreeMap, path::PathBuf};

use popeditor_core::{AssetInfo, Design, DesignWarning, Preset, Template};

use super::attempts::{attempts, Call};
use super::prompt::{self, Delivery, PromptInput, PromptTooLarge};
use super::select::Providers;
use super::Cause;
use crate::ai::conn::{Transport, CONNS};
use crate::ai::model::{self, ModelChoice};
use crate::ai::run::{Attachment, ImageExt, RunError, RunInput, DEADLINE};
use crate::error::{AppError, ErrorCode};
use crate::skills::Picked;
use assign::{add_photo_slot, assign};
use normalize::{normalize, BadResponse};
use serde::Deserialize;
// generate_*_tests 가 `super::*` 로 쓰는 이름(재요청 루프가 attempts 로, 자동 판정이 select 로 옮겨 본문에서는 안 씀).
#[cfg(test)]
use {
    super::select::AUTO, crate::ai::run as ai_run, crate::ai::RunErrorKind,
    std::sync::atomic::Ordering,
};

/// CLI 실행 한 번. 실제는 `ai::run::run`, 테스트는 대역 클로저(s4-structure §4).
pub(crate) trait Run: Fn(&RunInput) -> Result<String, RunError> {}
impl<F: Fn(&RunInput) -> Result<String, RunError>> Run for F {}

/// 첨부 하나: 자산 키(`from_ai` 의 첨부 번호 → 키)·원래 파일 정보(프롬프트)·임시 폴더 원본(작업 폴더로 복사).
pub(crate) struct Attached {
    pub key: String,
    pub info: AssetInfo,
    pub source: PathBuf,
    pub ext: ImageExt,
}

/// 요청의 모델·추론 강도(이번 요청만, 화면 `choice`). `provider` = 화면이 값을 보여 준 제공자 id(모르는 id = E_FORMAT).
/// 실행 대상이 그 제공자면 그 카탈로그로 검사(model null = CLI 기본값, 강도를 지원하면 effort 필수, 아니면 null 만),
/// 다르면 버리고 실행 대상의 설정값(spec F5).
#[derive(Deserialize)]
pub(crate) struct ChoiceRequest {
    pub provider: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// 생성 요청. 프롬프트 글자 수·첨부 개수·tmp 키 검사는 명령 경계 몫이다.
pub(crate) struct Request<'a> {
    pub preset: &'a Preset,
    /// 자동 배정 후보(기본 + 내 템플릿).
    pub templates: Vec<Template>,
    /// 직접 고른 템플릿. 있으면 N개 모두 이 템플릿.
    pub chosen: Option<Template>,
    pub count: usize,
    pub prompt: &'a str,
    pub attachments: &'a [Attached],
    /// `"auto"` 또는 연결 id.
    pub provider: &'a str,
    /// 설정의 제공자별 모델·강도(`Prefs::choice`). 칸이 없는 제공자는 기본값.
    pub choices: BTreeMap<String, ModelChoice>,
    /// 실행 대상이 `choice.provider` 면 설정 대신 이 값(목록 밖·미지원 = E_FORMAT, 실행 안 함). 설정은 바꾸지 않는다.
    pub choice: Option<&'a ChoiceRequest>,
    /// 지시문 스킬 구역(비면 구역 없음 — 문서 바이트 불변).
    pub skills: &'a [Picked],
    /// 템플릿 배정과 요소 ID 의 난수.
    pub seed: u64,
    pub cancel: Arc<AtomicBool>,
}

/// 진행 알림(JobEvent `started`·`retrying` 의 재료).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Progress {
    /// 실행할 제공자 id.
    Started(&'static str),
    Retrying,
}

/// JobEvent `done` 의 시안 한 칸(화면 계약, camelCase).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Variant {
    pub design: Design,
    pub template_id: String,
    pub template_name: String,
    pub warnings: Vec<DesignWarning>,
    /// 첨부 하나 이상을 그림 대신 글 설명으로 전했다(이미지 입력 없는 연결, HTTP 연결의 SVG).
    pub image_as_text: bool,
}

pub(crate) struct Generated {
    pub provider: &'static str,
    /// 성공한 시안(1..=요청 수). 적으면 일부 성공.
    pub designs: Vec<Variant>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Failure {
    /// 실행하지 않았다(시안 수·제공자·템플릿·문서 크기).
    Refused(AppError),
    /// 실행 뒤 실패: 제공자 id·원인(재시도 버튼 판단, select)·화면 오류.
    Failed(&'static str, Cause, AppError),
}

struct Plan {
    provider: &'static str,
    /// 후보 템플릿(시안을 프리셋 크기에 맞춤).
    templates: Vec<Template>,
    /// 시안 순서대로 `templates` 의 번호.
    slots: Vec<usize>,
    image_as_text: bool,
    input: RunInput,
}

/// 생성 한 번. 결과·실패 모두 여기서 로그를 남긴다(호출부는 다시 남기지 않는다).
pub(crate) fn generate(
    mut req: Request,
    providers: &Providers,
    run: &dyn Run,
    notify: &mut dyn FnMut(Progress),
) -> Result<Generated, Failure> {
    let plan = match prepare(&mut req, providers) {
        Ok(plan) => plan,
        Err(e) => {
            log::log!(target: "jobs", e.level(), "provider={:?} attempt=0 class=refused designs=0/{} {}", req.provider, req.count, e.for_log());
            return Err(Failure::Refused(e));
        }
    };
    notify(Progress::Started(plan.provider));
    let (provider, n) = (plan.provider, plan.slots.len());
    let zero = format!("designs=0/{n}");
    let call = Call {
        input: &plan.input,
        provider,
        zero: &zero,
    };
    attempts(&call, run, notify, &|payload| {
        let (designs, fixes) =
            normalize(payload, &plan, &req).map_err(|BadResponse(s, r)| (s, r))?;
        let tally = format!("designs={}/{n}", designs.len());
        Ok((Generated { provider, designs }, tally, fixes))
    })
}

/// 실행 전 판정과 입력 조립.
fn prepare(req: &mut Request, providers: &Providers) -> Result<Plan, AppError> {
    check_request(req)?;
    let provider = providers.resolve(req.provider).map_err(|r| r.app_error())?;
    let choice = resolve_choice(req, provider)?;
    let conn = CONNS.iter().find(|c| c.id == provider);
    let delivery = match conn.map(|c| (c.image_input, c.transport)) {
        Some((true, Transport::Cli)) => Delivery::Files,
        Some((true, Transport::Http)) => Delivery::Inline,
        _ => Delivery::Text,
    };
    let photos = req.attachments.iter().any(|a| prompt::is_photo(&a.info));
    let (mut used, slots) = assign(req, photos)?;
    let templates = slots.iter().map(|&i| (&*used[i].id, &used[i].design));
    let attachments = req.attachments.iter().map(|a| (a.ext, &a.info));
    let stdin = prompt::build(&PromptInput {
        preset: req.preset,
        templates: &templates.collect::<Vec<_>>(),
        attachments: &attachments.collect::<Vec<_>>(),
        delivery,
        prompt: req.prompt,
        skills: req.skills,
        seed: req.seed,
    })
    .map_err(too_large)?;
    if photos {
        add_photo_slot(&mut used);
    }
    let copies = req.attachments.iter().map(|a| Attachment {
        source: a.source.clone(),
        ext: a.ext,
        name: a.info.name.clone(),
    });
    let input = RunInput {
        provider: provider.to_owned(),
        stdin,
        schema: schema_line(),
        attachments: copies.collect(),
        choice,
        deadline: DEADLINE,
        cancel: Arc::clone(&req.cancel),
    };
    Ok(Plan {
        provider,
        templates: used,
        slots,
        image_as_text: (req.attachments.iter()).any(|a| !delivery.as_image(a.ext)),
        input,
    })
}

/// 제공자 판정 전 요청 검사: 시안 수 범위, choice 의 연결 id.
fn check_request(req: &Request) -> Result<(), AppError> {
    let limits = popeditor_core::limits::get();
    let count = limits.designs_min..=limits.designs_max;
    if !count.contains(&req.count) {
        let (min, max) = (count.start().to_string(), count.end().to_string());
        let params = [("field", "count"), ("min", &*min), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params));
    }
    let known = |id: &str| CONNS.iter().any(|c| c.id == id);
    if req.choice.is_some_and(|c| !known(&c.provider)) {
        let params = [("field", "provider"), ("example", "claude")];
        return Err(AppError::new(ErrorCode::Format, &params));
    }
    Ok(())
}

/// 실행 대상(자동이면 판정 결과)이 화면 표시 제공자면 요청 choice 를 그 카탈로그로 검사, 아니면 실행 대상의 설정값.
fn resolve_choice(req: &Request, provider: &'static str) -> Result<ModelChoice, AppError> {
    match req.choice {
        Some(c) if c.provider == provider => {
            model::validate(provider, c.model.as_deref(), c.effort.as_deref())
        }
        other => {
            if other.is_some() {
                log::info!(target: "jobs", "choice ignored: runner differs from shown provider, provider={provider} uses settings");
            }
            Ok((req.choices.get(provider).copied())
                .unwrap_or_else(|| model::normalize(provider, None, None)))
        }
    }
}

/// shortcut: 요청 문서 크기 전용 코드가 없어 가장 가까운 E_RANGE(KiB)로 둔다, 오류 코드 표에 전용 코드를 더하면 그것으로.
fn too_large(e: PromptTooLarge) -> AppError {
    let max = (prompt::MAX_BYTES / 1024).to_string();
    let params = [("field", "L_FIELD_REQUEST"), ("min", "1"), ("max", &*max)];
    AppError::new(ErrorCode::Range, &params).with_cause(format!("prompt bytes={}", e.bytes))
}

/// 스키마 한 줄. claude 는 argv 로 받는데 Windows `.cmd` 는 인자 속 줄바꿈을 넘기지 못한다.
fn schema_line() -> String {
    let schema = serde_json::from_str::<serde_json::Value>(prompt::SCHEMA);
    schema
        .expect("embedded generate.schema.json parses")
        .to_string()
}

#[path = "assign.rs"]
mod assign;
#[path = "normalize.rs"]
mod normalize;

#[cfg(test)]
#[path = "generate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "generate_model_tests.rs"]
mod model_tests;

#[cfg(test)]
#[path = "generate_photo_tests.rs"]
mod photo_tests;
