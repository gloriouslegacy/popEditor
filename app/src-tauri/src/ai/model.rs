// ai model: 제공자별 고정 모델·추론 강도 카탈로그와 선택값 검사·정규화(spec F2 가정 "모델·추론 강도 전달(2026-12-09)").
// argv 로 가는 값이라 카탈로그 안 값(&'static str)과 열거형만 통과한다(자유 문자열 금지). CLI 인자 모양은 제공자 파일.
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::catalog as fixed;
use super::conn::{Transport, CONNS};
use super::fetched;
use crate::error::{AppError, ErrorCode};

/// 추론 강도. 화면 `낮음`·`보통`·`높음`·`매우 높음`·`최대` = CLI 값 low·medium·high·xhigh·max.
/// 선언 순서가 강도 순서다(`Ord`, 실행 때 낮춤이 씀).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

const ALL_EFFORTS: [Effort; 5] = [
    Effort::Low,
    Effort::Medium,
    Effort::High,
    Effort::Xhigh,
    Effort::Max,
];

impl Effort {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

/// 한 제공자의 고정 목록. `models` 에 `CLI 기본값`(None)은 넣지 않는다. `efforts` 가 비면 강도 지원 안 함.
#[derive(Clone, Copy)]
pub(crate) struct Catalog {
    pub models: &'static [&'static str],
    pub efforts: &'static [Effort],
}

struct ConnList {
    id: &'static str,
    models: Vec<&'static str>,
    efforts: Vec<Effort>,
}

// 연결 7종 모두 catalog.json 고정 목록(CLI 는 argv 로 감). claude 는 전체 ID 만(별칭은 사용자 env 로 다른 모델이 될 수
// 있음), codex 는 예비 목록, agy 는 빈 목록. HTTP 연결과 agy 는 조회 등록부(`fetched`)도 허용(V-9, agy 는 F2 2026-12-16).
// 공통 강도 = 목록의 모든 모델이 지원하는 것(모델 None·카탈로그에 없는 등록부 모델에 쓰는 안전한 값).
static LISTS: LazyLock<Vec<ConnList>> = LazyLock::new(|| {
    CONNS
        .iter()
        .map(|c| {
            let list = fixed::models(c.id);
            let all = |e: &Effort| !list.is_empty() && list.iter().all(|m| m.efforts.contains(e));
            ConnList {
                id: c.id,
                models: list.iter().map(|m| m.id).collect(),
                efforts: ALL_EFFORTS.into_iter().filter(all).collect(),
            }
        })
        .collect()
});

pub(crate) fn catalog(id: &str) -> Catalog {
    let found = LISTS.iter().find(|c| c.id == id);
    let (models, efforts) = found.map_or((&[][..], &[][..]), |c| (&c.models[..], &c.efforts[..]));
    Catalog { models, efforts }
}

/// 실행에 쓸 선택값. model None = CLI 기본값(모델 인자 없음), effort None = 지정 안 함(강도 인자 없음).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModelChoice {
    pub model: Option<&'static str>,
    pub effort: Option<Effort>,
}

/// 저장 경계 검사: 목록 밖 모델, 그 모델이 지원하지 않는 강도, 강도를 지원하는데 비운 값 = E_FORMAT.
/// 모델 null 은 `CLI 기본값`, codex 는 `CLI 기본값` 이 없어 기본 모델(`normalize` 와 같은 값).
/// claude·목록을 읽은 agy 는 `CLI 기본값` 이 없고 null 도 E_FORMAT, example 은 기본 모델(spec F18 무결성).
pub(crate) fn validate(
    id: &str,
    model: Option<&str>,
    effort: Option<&str>,
) -> Result<ModelChoice, AppError> {
    let format = |field, example| {
        AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
    };
    let model = match model {
        None if matches!(id, "claude" | "agy") => match default_model(id) {
            Some(example) => return Err(format("model", example)),
            None => None,
        },
        None => default_model(id),
        Some(m) => Some(find_model(id, m).ok_or_else(|| format("model", "L_AI_MODEL_DEFAULT"))?),
    };
    let levels = efforts_of(id, model);
    let effort = match effort {
        None if levels.is_empty() => None,
        e => {
            let example = levels.first().map_or("null", |l| l.as_str());
            Some(
                e.and_then(|e| find_effort(&levels, e))
                    .ok_or_else(|| format("effort", example))?,
            )
        }
    };
    Ok(ModelChoice { model, effort })
}

/// 기본 모델·강도가 정해진 연결(spec F2: codex 2026-12-17, F18: claude·agy 바탕 2026-12-17 사용자 확정).
/// 그 밖은 `CLI 기본값`·낮음.
const LISTED_DEFAULTS: [(&str, &str, Effort); 3] = [
    ("claude", "claude-sonnet-5-5", Effort::High),
    ("codex", "gpt-6-luna", Effort::Medium),
    ("agy", "gemini-4-hydrogen", Effort::Medium),
];

/// 표의 연결이면 기본 모델(`models` 에 없으면 그 첫 모델, 비면 None), 아니면 None(`CLI 기본값`).
fn default_model(id: &str) -> Option<&'static str> {
    let (_, want, _) = LISTED_DEFAULTS.iter().find(|(c, ..)| *c == id)?;
    let listed = models(id);
    let found = listed.iter().copied().find(|m| m == want);
    found.or_else(|| listed.first().copied())
}

/// 모델 선택지에 `CLI 기본값`(모델 인자 없음)이 있는가. claude·codex·목록을 읽은 agy 는 없다.
pub(crate) fn cli_default(id: &str) -> bool {
    default_model(id).is_none()
}

/// 읽기 정규화(오류 없음): 비었거나 목록 밖 모델은 `default_model`(대개 CLI 기본값).
/// 비었거나 그 모델이 지원하지 않는 강도는 기본(표의 값, 없으면 낮음 — 그 모델에 없으면 `lowered`, 강도가 없으면 None).
/// 옛 agy 저장값(원래 CLI id `<바탕>-<강도>`)은 바탕 + 그 강도(그 바탕에 없으면 `lowered`, spec F18).
pub(crate) fn normalize(id: &str, model: Option<&str>, effort: Option<&str>) -> ModelChoice {
    let want = (LISTED_DEFAULTS.iter().find(|(c, ..)| *c == id)).map_or(Effort::Low, |d| d.2);
    let stored = model.and_then(|m| stored_model(id, m));
    let model = stored.map(|s| s.0).or_else(|| default_model(id));
    let levels = efforts_of(id, model);
    let fit = |e| (!levels.is_empty()).then(|| lowered(&levels, e));
    let old = stored.and_then(|s| s.1).and_then(fit);
    ModelChoice {
        model,
        effort: old
            .or_else(|| effort.and_then(|e| find_effort(&levels, e)))
            .or_else(|| fit(want)),
    }
}

/// 읽은 모델: 목록에 있으면 그대로, agy 의 옛 CLI id 면 목록에 있는 바탕과 끝 낱말 강도.
fn stored_model(id: &str, m: &str) -> Option<(&'static str, Option<Effort>)> {
    if let Some(found) = find_model(id, m) {
        return Some((found, None));
    }
    let (base, effort) = super::agy_split::parse(m);
    let effort = effort.filter(|_| id == "agy")?;
    Some((find_model(id, base)?, Some(effort)))
}

/// 고를 수 있는 모델: 고정 목록 순서 다음 고정 목록에 없는 등록부 모델. CLI 연결은 읽은 목록이 있으면 그것만
/// (CLI 가 실제로 받는 목록, 예비 고정 목록에만 있는 모델은 목록 밖 — spec F2 2026-12-17).
/// 등록부의 CLI 연결 ID 는 `fetched` 가 옵션으로 읽히지 않게 거른 값만이다(argv 보장).
pub(crate) fn models(id: &str) -> Vec<&'static str> {
    let fixed = catalog(id).models;
    // 등록부가 없는 연결은 읽지 않는다(settings build 가 연결마다 등록부를 한 번만 읽게).
    let read = if fetched::listed(id) {
        fetched::ids(id)
    } else {
        Vec::new()
    };
    let cli = CONNS
        .iter()
        .any(|c| c.id == id && c.transport == Transport::Cli);
    if cli && !read.is_empty() {
        return read;
    }
    let extra = read.into_iter().filter(|m| !fixed.contains(m));
    fixed.iter().copied().chain(extra).collect()
}

fn find_model(id: &str, m: &str) -> Option<&'static str> {
    models(id).into_iter().find(|&x| x == m)
}

fn find_effort(levels: &[Effort], e: &str) -> Option<Effort> {
    levels.iter().copied().find(|x| x.as_str() == e)
}

/// 그 모델의 강도(spec F18, 화면 effortsByModel·저장·요청 경계·실행 낮춤의 단일 원천): CLI 가 준 강도(`read` — agy
/// 바탕·codex) → 고정 목록의 그 모델 강도 → 연결 공통 강도(모델 None·카탈로그에 없는 등록부 모델). agy 는 고정
/// 목록·공통 강도가 비어 강도 없는 바탕 = 빈 목록. codex 예비 목록의 강도는 쓰지 않는다(모르면 공통).
pub(crate) fn model_efforts(
    id: &str,
    model: Option<&str>,
    read: &BTreeMap<&str, Vec<Effort>>,
) -> Vec<Effort> {
    let fixed = if id == "codex" {
        &[][..]
    } else {
        fixed::models(id)
    };
    let own = model.and_then(|m| {
        (read.get(m).cloned())
            .or_else(|| fixed.iter().find(|e| e.id == m).map(|e| e.efforts.clone()))
    });
    own.unwrap_or_else(|| catalog(id).efforts.to_vec())
}

/// 저장·요청 경계·읽기 정규화의 강도. codex 는 공통 강도를 받고 실행 때 낮춘다(spec F2 66행 — CLI 가 준 강도를 안 봄).
fn efforts_of(id: &str, model: Option<&str>) -> Vec<Effort> {
    let read = if id == "codex" {
        BTreeMap::new()
    } else {
        fetched::efforts(id)
    };
    model_efforts(id, model, &read)
}

/// 그 제공자의 모델·강도 CLI 인자. 선택값을 인자로 받아 호출자(jobs)가 요청마다 덮어쓸 수 있다.
/// 강도는 그 모델이 지원하지 않으면 `lowered`(codex 는 CLI 가 준 강도 기준). agy 는 바탕·강도를 원래 CLI id 하나로
/// 되돌린다(강도 없는 바탕은 강도 무시).
pub(crate) fn args(id: &str, choice: &ModelChoice) -> Vec<OsString> {
    let levels = model_efforts(id, choice.model, &fetched::efforts(id));
    let fit = ModelChoice {
        effort: (choice.effort).map(|e| lowered(&levels, e)),
        ..*choice
    };
    match id {
        "claude" => super::claude::model_args(&fit),
        "codex" => super::codex::model_args(&fit),
        "agy" => super::agy::model_args(
            choice
                .model
                .and_then(|m| fetched::cli_id(id, m, fit.effort.filter(|_| !levels.is_empty()))),
        ),
        _ => Vec::new(),
    }
}

/// 모델이 지원하지 않는 강도는 지원 강도 중 그보다 낮은 것 가운데 가장 높은 값(없으면 지원 강도 첫 값 — agy 는
/// 낮음→높음 순이라 가장 낮은 값)으로 보낸다. 강도 정보가 없으면 그대로(spec F2 2026-12-17·F18).
pub(crate) fn lowered(levels: &[Effort], e: Effort) -> Effort {
    if levels.contains(&e) {
        return e;
    }
    let below = levels.iter().copied().filter(|&l| l < e).max();
    below.or(levels.first().copied()).unwrap_or(e)
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
