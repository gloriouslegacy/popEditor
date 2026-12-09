// jobs generate: 시안 생성 흐름(spec F5·F6, s4-structure §3). 선택 → 배정 → 프롬프트 → Run → 정규화(from_ai → apply_brand
// → conform → validate_design → 경고) → 형식 오류 1회 재요청 → 일부 성공 M/N. 작업의 종단: 시도마다 `jobs:` 한 줄(D6-1).
use std::sync::{atomic::AtomicBool, atomic::Ordering, Arc};
use std::{ops::RangeInclusive, path::PathBuf, time::Instant};

use popeditor_core::{
    apply_brand, conform, design_warnings, extract_json, fit_to, from_ai, parse_wire,
    validate_design, AiFixes, AssetInfo, Design, DesignWarning, Preset, Template, WireDesign,
};

use super::pick::{self, Candidate};
use super::prompt::{self, PromptInput, PromptTooLarge};
use super::select::{Providers, AUTO};
use super::Cause;
use crate::ai::run::{self as ai_run, Attachment, ImageExt, RunError, RunInput, DEADLINE};
use crate::ai::{self, AuthKind, RunErrorKind};
use crate::error::{AppError, ErrorCode};

// shortcut: limits.json 에 시안 수 키가 없어 여기 상수, 키가 생기면 거기서 읽는다.
const COUNT: RangeInclusive<usize> = 1..=4;
/// 첫 요청 + 형식 오류 재요청 1회(spec F6).
const ATTEMPTS: u32 = 2;

/// CLI 실행 한 번. 실제는 `ai::run::run`, 테스트는 대역 클로저(s4-structure §4).
pub(crate) trait Run: Fn(&RunInput) -> Result<String, RunError> {}
impl<F: Fn(&RunInput) -> Result<String, RunError>> Run for F {}

/// 시도 로그 한 줄(레벨·class·성공 시안 수·나머지 칸).
type Log<'a> = &'a dyn Fn(log::Level, &str, usize, &dyn std::fmt::Display);
type Once = Result<Generated, Result<String, Failure>>;
type Normalized = Result<(Vec<Variant>, String), BadResponse>;

/// 첨부 하나: 자산 키(`from_ai` 의 첨부 번호 → 키)·원래 파일 정보(프롬프트)·임시 폴더 원본(작업 폴더로 복사).
pub(crate) struct Attached {
    pub key: String,
    pub info: AssetInfo,
    pub source: PathBuf,
    pub ext: ImageExt,
}

/// 생성 요청. 프롬프트 글자 수·첨부 개수·tmp 키 검사는 명령 경계 몫이다.
pub(crate) struct Request<'a> {
    /// 로그 상관 ID(작업 ID).
    pub job: &'a str,
    pub preset: &'a Preset,
    /// 자동 배정 후보(기본 + 내 템플릿).
    pub templates: Vec<Template>,
    /// 직접 고른 템플릿. 있으면 N개 모두 이 템플릿.
    pub chosen: Option<Template>,
    pub count: usize,
    pub prompt: &'a str,
    pub attachments: &'a [Attached],
    /// `"auto"` 또는 제공자 id.
    pub provider: &'a str,
    /// "API 키로 재시도"(그 요청만). 제공자를 id 로 지정한 요청에만 허용.
    pub auth_override: Option<AuthKind>,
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

pub(crate) struct Variant {
    pub design: Design,
    pub template_id: String,
    pub template_name: String,
    pub warnings: Vec<DesignWarning>,
    /// 제공자가 이미지 입력을 못 받아 첨부를 글로 전했다.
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

/// 형식 오류의 단계와 사유(로그 전용, 응답 내용 없음).
struct BadResponse(&'static str, String);

struct Plan {
    provider: &'static str,
    name: &'static str,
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
            log::log!(target: "jobs", e.level(), "job={:?} provider={:?} attempt=0 class=refused designs=0/{} {}", req.job, req.provider, req.count, e.for_log());
            return Err(Failure::Refused(e));
        }
    };
    notify(Progress::Started(plan.provider));
    attempts(&req, &plan, run, notify)
}

/// 실행 전 판정과 입력 조립. 자동 + API 키 재시도는 거부한다(다른 제공자로 가면 "그 제공자만 API 키로"를 못 지킴).
/// 실행 인증 방식은 resolve 판정과 같은 값(요청 override, 없으면 설정)이다.
fn prepare(req: &mut Request, providers: &Providers) -> Result<Plan, AppError> {
    if !COUNT.contains(&req.count) {
        let (min, max) = (COUNT.start().to_string(), COUNT.end().to_string());
        let params = [("field", "count"), ("min", &*min), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params));
    }
    if req.provider == AUTO && req.auth_override.is_some() {
        return Err(AppError::new(ErrorCode::Required, &[("field", "provider")]));
    }
    let resolved = providers.resolve(req.provider, req.auth_override);
    let provider = resolved.map_err(|r| r.app_error())?;
    let auth = req.auth_override.or(providers.auth.get(provider).copied());
    let mut specs = ai::PROVIDERS.iter().map(|p| p.spec());
    let spec = specs.find(|s| s.id == provider);
    let image_input = spec.is_some_and(|s| s.image_input);
    let (used, slots) = assign(req)?;
    let templates = slots.iter().map(|&i| (&*used[i].id, &used[i].design));
    let attachments = req.attachments.iter().map(|a| (ext_name(a.ext), &a.info));
    let stdin = prompt::build(&PromptInput {
        preset: req.preset,
        templates: &templates.collect::<Vec<_>>(),
        attachments: &attachments.collect::<Vec<_>>(),
        image_input,
        prompt: req.prompt,
    })
    .map_err(too_large)?;
    let copies = req.attachments.iter().map(|a| Attachment {
        source: a.source.clone(),
        ext: a.ext,
    });
    let input = RunInput {
        provider: provider.to_owned(),
        stdin,
        schema: schema_line(),
        attachments: copies.collect(),
        auth: auth.unwrap_or(AuthKind::Account),
        deadline: DEADLINE,
        cancel: Arc::clone(&req.cancel),
    };
    Ok(Plan {
        provider,
        name: spec.map_or(provider, |s| s.display_name),
        templates: used,
        slots,
        image_as_text: !image_input && !req.attachments.is_empty(),
        input,
    })
}

/// 후보 템플릿 전부(시안을 프리셋 크기에 맞춤)와 시안마다 배정한 번호. 직접 선택이면 모두 그 템플릿.
fn assign(req: &mut Request) -> Result<(Vec<Template>, Vec<usize>), AppError> {
    let none = || AppError::new(ErrorCode::Required, &[("field", "template")]);
    let chosen = req.chosen.as_ref().map(|t| t.id.clone());
    let pool = req.chosen.take().into_iter();
    let pool: Vec<Template> = pool.chain(std::mem::take(&mut req.templates)).collect();
    let candidates: Vec<_> = pool
        .iter()
        .map(|t| Candidate {
            id: &t.id,
            width: t.design.canvas.w,
            height: t.design.canvas.h,
        })
        .collect();
    let (w, h) = (req.preset.w, req.preset.h);
    let assigned = pick::assign((w, h), &candidates, req.count, chosen.as_deref(), req.seed);
    let slot = |id: &&str| pool.iter().position(|t| t.id == *id);
    let slots = assigned.and_then(|a| a.ids.iter().map(slot).collect());
    let slots = slots.ok_or_else(none)?;
    let fit = |t: Template| Template {
        design: fit_to(t.design, w, h),
        ..t
    };
    Ok((pool.into_iter().map(fit).collect(), slots))
}

/// 형식 오류면 같은 입력으로 한 번 더 묻는다. 재요청 앞에서도 취소 플래그를 본다.
fn attempts(
    req: &Request,
    plan: &Plan,
    run: &dyn Run,
    notify: &mut dyn FnMut(Progress),
) -> Result<Generated, Failure> {
    let (provider, n) = (plan.provider, plan.slots.len());
    let mut attempt = 1;
    loop {
        let start = Instant::now();
        let log = |level: log::Level, class: &str, m: usize, rest: &dyn std::fmt::Display| {
            log::log!(target: "jobs", level, "job={:?} provider={provider} attempt={attempt} class={class} ms={} designs={m}/{n} {rest}", req.job, start.elapsed().as_millis());
        };
        let wire = match once(req, plan, run, &log) {
            Ok(done) => return Ok(done),
            Err(Err(failure)) => return Err(failure),
            Err(Ok(wire)) => wire,
        };
        if attempt == ATTEMPTS {
            let error = AppError::new(ErrorCode::BadResponse, &[("provider", plan.name)]);
            log(error.level(), "E_BAD_RESPONSE", 0, &wire);
            let error = error.with_cause(wire);
            return Err(Failure::Failed(provider, Cause::BadResponse, error));
        }
        log(log::Level::Warn, "E_BAD_RESPONSE", 0, &wire);
        if req.cancel.load(Ordering::SeqCst) {
            let error = AppError::new(ErrorCode::Cancelled, &[]);
            log(error.level(), "E_CANCELLED", 0, &"before retry");
            return Err(Failure::Failed(provider, Cause::Cancelled, error));
        }
        notify(Progress::Retrying);
        attempt += 1;
    }
}

/// 실행 한 번과 정규화. 형식 오류는 `Err(Ok(로그 칸))` 으로 돌려 재요청을 맡기고, 그 밖의 실패는 여기서 남긴다.
fn once(req: &Request, plan: &Plan, run: &dyn Run, log: Log) -> Once {
    let provider = plan.provider;
    let (BadResponse(stage, reason), bytes) = match run(&plan.input) {
        Ok(payload) => match normalize(&payload, plan, req) {
            Ok((designs, fixes)) => {
                log(log::Level::Info, "ok", designs.len(), &fixes);
                return Ok(Generated { provider, designs });
            }
            Err(bad) => {
                log::debug!(target: "ai_wire", "job={:?} provider={provider} response={payload:?}", req.job);
                (bad, payload.len())
            }
        },
        Err(e) if e.cause == ai_run::Cause::Cli(RunErrorKind::BadEnvelope) => {
            (BadResponse("envelope", e.why.unwrap_or_default()), 0)
        }
        Err(e) => {
            let class = e.cause.code().as_str();
            let error = e.app_error().with_cause(e.why.as_deref().unwrap_or("-"));
            log(error.level(), class, 0, &error.for_log());
            // NoProvider(모르는 id)는 실행 전 판정과 같은 거부로 둔다.
            return Err(Err(match Cause::from_run(&e.cause) {
                Some(cause) => Failure::Failed(provider, cause, error),
                None => Failure::Refused(error),
            }));
        }
    };
    Err(Ok(format!("stage={stage} reason={reason:?} bytes={bytes}")))
}

/// 응답 → 시안들과 고친 수 로그 칸. 요청 수까지만 받고(넘으면 앞에서 자름) 한 안이 실패하면 그 안만 버린다.
/// 남은 것이 없으면 형식 오류.
fn normalize(payload: &str, plan: &Plan, req: &Request) -> Normalized {
    let wire = extract_json(payload).and_then(parse_wire);
    let wire = wire.map_err(|e| BadResponse(e.stage(), e.to_string()))?;
    let (mut designs, mut fixes, mut first_err) = (Vec::new(), AiFixes::default(), None);
    for (draft, &i) in wire.designs.iter().zip(&plan.slots) {
        let template = &plan.templates[i];
        match one(draft, &template.design, req, &mut fixes) {
            Ok(design) => designs.push(Variant {
                warnings: design_warnings(&design, req.preset),
                design,
                template_id: template.id.clone(),
                template_name: template.name.clone(),
                image_as_text: plan.image_as_text,
            }),
            Err(reason) => first_err = first_err.or(Some(reason)),
        }
    }
    if designs.is_empty() {
        return Err(BadResponse(
            "normalize",
            first_err.unwrap_or("no designs".into()),
        ));
    }
    let f = fixes;
    let (d, c, r, t) = (f.dropped, f.clamped, f.recolored, f.truncated);
    let text = format!("dropped={d} clamped={c} recolored={r} truncated={t}");
    Ok((designs, text))
}

/// 초안 하나 → 검증된 시안. 성공한 안의 고친 수를 `fixes` 에 더한다(conform 이 버린 요소는 dropped).
fn one(
    draft: &WireDesign,
    template: &Design,
    req: &Request,
    fixes: &mut AiFixes,
) -> Result<Design, String> {
    let (preset, id_seed) = (req.preset, (req.seed >> 32) as u32);
    let keys: Vec<String> = req.attachments.iter().map(|a| a.key.clone()).collect();
    let (design, f) = from_ai(draft, preset, &keys, id_seed).map_err(|e| e.to_string())?;
    let conformed = conform(apply_brand(design, preset), template, preset);
    let (design, dropped) = conformed.map_err(|e| e.to_string())?;
    if let Some(bad) = validate_design(&design, preset).first() {
        return Err(format!("invalid {}:{:?}", bad.field, bad.kind));
    }
    fixes.dropped += f.dropped + dropped;
    fixes.clamped += f.clamped;
    fixes.recolored += f.recolored;
    fixes.truncated += f.truncated;
    Ok(design)
}

/// shortcut: 요청 문서 크기 전용 코드가 없어(error.rs 350줄) 가장 가까운 E_RANGE(KiB)로 둔다, 코드 표를 나누면 전용 코드로.
fn too_large(e: PromptTooLarge) -> AppError {
    let max = (prompt::MAX_BYTES / 1024).to_string();
    let params = [("field", "request"), ("min", "1"), ("max", &*max)];
    AppError::new(ErrorCode::Range, &params).with_cause(format!("prompt bytes={}", e.bytes))
}

/// 작업 폴더 복사본 `a<n>.<ext>` 의 ext(ai run 과 같은 이름).
fn ext_name(ext: ImageExt) -> &'static str {
    match ext {
        ImageExt::Png => "png",
        ImageExt::Jpg => "jpg",
        ImageExt::Svg => "svg",
    }
}

/// 스키마 한 줄. claude 는 argv 로 받는데 Windows `.cmd` 는 인자 속 줄바꿈을 넘기지 못한다.
fn schema_line() -> String {
    let schema = serde_json::from_str::<serde_json::Value>(prompt::SCHEMA);
    schema
        .expect("embedded generate.schema.json parses")
        .to_string()
}

#[cfg(test)]
#[path = "generate_tests.rs"]
mod tests;
