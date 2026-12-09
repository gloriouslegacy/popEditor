// jobs edit: AI 대화 수정 흐름(spec F7, s5-structure 결정 4). 지정 제공자(자동 없음) → 요청 choice 또는 그 제공자 설정 모델·강도 →
// edit_prompt → Run(첨부 파일 없음) → 형식 오류 1회 재요청(attempts, parse = parse_ops → apply_ops, 요소 0 개도 형식 오류)
// → 결과 validate_design 실패 = Refused → summarize_diff. 종단: 시도마다 `jobs: edit …` 한 줄(D6-1).
use std::collections::BTreeMap;
use std::sync::{atomic::AtomicBool, Arc};

use popeditor_core::{
    apply_ops, parse_ops, summarize_diff, validate_design, Design, DesignChange, Preset,
};

use super::attempts::{flow_attempts, Call};
use super::edit_prompt::{self, EditPromptInput};
use super::generate::{Failure, Progress, Run};
use super::prompt::{PromptTooLarge, MAX_BYTES};
use super::select::Providers;
use crate::ai::model::{self, ModelChoice};
use crate::ai::run::{RunInput, DEADLINE};
use crate::ai::{self, AuthKind};
use crate::error::{AppError, ErrorCode};

/// 실패 줄의 개수 칸(적용 수를 모를 때).
const ZERO: &str = "ops=0/0 skipped=0";

/// 수정 요청. 문장 길이·선택 요소·제공자 id 형식 검사는 명령 경계 몫이다.
pub(crate) struct EditRequest<'a> {
    pub preset: &'a Preset,
    /// 지금 시안.
    pub design: &'a Design,
    pub selected: Option<&'a str>,
    pub message: &'a str,
    /// 화면이 고른 제공자 id.
    pub provider: &'a str,
    /// "API 키로 재시도"(그 요청만).
    pub auth_override: Option<AuthKind>,
    /// 설정의 제공자별 모델·강도(spec F7). 칸이 없는 제공자는 기본값.
    pub choices: BTreeMap<String, ModelChoice>,
    /// 요청 choice(이번 요청만, 경계에서 검사됨). 있으면 설정 대신 이 값. 설정은 바꾸지 않는다.
    pub choice: Option<ModelChoice>,
    /// 작업 시드(새 요소 ID).
    pub seed: u64,
    pub cancel: Arc<AtomicBool>,
}

/// JobEvent `edited` 의 재료.
pub(crate) struct Edited {
    pub provider: &'static str,
    pub design: Design,
    pub changes: Vec<DesignChange>,
    /// 건너뛴 op(없는 id 등) — 화면의 `일부 변경을 적용하지 못했습니다`.
    pub skipped: usize,
}

/// 수정 한 번. 결과·실패 모두 여기서 로그를 남긴다(호출부는 다시 남기지 않는다).
pub(crate) fn edit(
    req: EditRequest,
    providers: &Providers,
    run: &dyn Run,
    notify: &mut dyn FnMut(Progress),
) -> Result<Edited, Failure> {
    let (provider, name, input) = match prepare(&req, providers) {
        Ok(ready) => ready,
        Err(e) => {
            log::log!(target: "jobs", e.level(), "edit provider={:?} attempt=0 class=refused {ZERO} {}", req.provider, e.for_log());
            return Err(Failure::Refused(e));
        }
    };
    notify(Progress::Started(provider));
    let call = Call {
        input: &input,
        provider,
        name,
        zero: ZERO,
    };
    let id_seed = (req.seed >> 32) as u32;
    let checked = flow_attempts("edit ", &call, run, notify, &|payload| {
        let ops = parse_ops(payload).map_err(|e| (e.stage(), e.to_string()))?;
        let (design, n) = apply_ops(req.design.clone(), &ops, req.preset, &[], id_seed);
        if design.elements.is_empty() {
            return Err(("normalize", "no elements left".into()));
        }
        let tally = format!("ops={}/{} skipped={}", n.applied, ops.ops.len(), n.skipped);
        let f = &n.fixes;
        let (d, c, r, t) = (f.dropped, f.clamped, f.recolored, f.truncated);
        let fixes = format!("dropped={d} clamped={c} recolored={r} truncated={t}");
        let checked = match validate_design(&design, req.preset).first() {
            Some(bad) => Err(format!("result {bad:?}")),
            None => Ok(Edited {
                provider,
                changes: summarize_diff(req.design, &design),
                design,
                skipped: n.skipped,
            }),
        };
        Ok((checked, tally, fixes))
    })?;
    // 입력 시안이 검증을 통과했으면 결과도 통과한다(apply_ops). 실패는 들어온 시안 몫이라 재요청하지 않는다.
    checked.map_err(|why| {
        let params = [("field", "design"), ("example", "Design")];
        let e = AppError::new(ErrorCode::Format, &params).with_cause(why);
        // 앞의 class=ok 는 응답 해석 성공(시도 줄), 이 줄이 결과 검증 거부의 종단이다.
        log::log!(target: "jobs", e.level(), "edit provider={provider} class=refused {ZERO} {}", e.for_log());
        Failure::Refused(e)
    })
}

/// 실행 전 판정과 입력 조립: 제공자 → 인증(요청 override, 없으면 설정) → 모델·강도 → 요청 문서.
fn prepare(
    req: &EditRequest,
    providers: &Providers,
) -> Result<(&'static str, &'static str, RunInput), AppError> {
    let resolved = providers.resolve(req.provider, req.auth_override);
    let provider = resolved.map_err(|r| r.app_error())?;
    let auth = req.auth_override.or(providers.auth.get(provider).copied());
    let choice = (req.choice.or_else(|| req.choices.get(provider).copied()))
        .unwrap_or_else(|| model::normalize(provider, None, None));
    let stdin = edit_prompt::build(&EditPromptInput {
        preset: req.preset,
        design: req.design,
        selected: req.selected,
        message: req.message,
    })
    .map_err(too_large)?;
    let spec = ai::PROVIDERS
        .iter()
        .map(|p| p.spec())
        .find(|s| s.id == provider);
    let input = RunInput {
        provider: provider.to_owned(),
        stdin,
        schema: schema_line(),
        attachments: Vec::new(),
        auth: auth.unwrap_or(AuthKind::Account),
        choice,
        deadline: DEADLINE,
        cancel: Arc::clone(&req.cancel),
    };
    Ok((provider, spec.map_or(provider, |s| s.display_name), input))
}

/// generate 의 `too_large` 와 같은 번역(E_RANGE KiB, 같은 shortcut — 요청 문서 크기 전용 코드 없음).
fn too_large(e: PromptTooLarge) -> AppError {
    let max = (MAX_BYTES / 1024).to_string();
    let params = [("field", "request"), ("min", "1"), ("max", &*max)];
    AppError::new(ErrorCode::Range, &params).with_cause(format!("prompt bytes={}", e.bytes))
}

/// 스키마 한 줄(claude argv, Windows `.cmd` 는 인자 속 줄바꿈을 못 넘김 — generate 와 같은 이유).
fn schema_line() -> String {
    let schema = serde_json::from_str::<serde_json::Value>(edit_prompt::SCHEMA);
    schema
        .expect("embedded edit.schema.json parses")
        .to_string()
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
