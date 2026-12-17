// ai model: 제공자별 고정 모델·추론 강도 카탈로그와 선택값 검사·정규화(spec F2 가정 "모델·추론 강도 전달(2026-12-09)").
// argv 로 가는 값이라 카탈로그 안 값(&'static str)과 열거형만 통과한다(자유 문자열 금지). CLI 인자 모양은 제공자 파일.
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
// 강도 = 목록의 모든 모델이 지원하는 것(모델 None 이어도 안전한 값만).
// shortcut: HTTP 연결도 모델별이 아니라 공통 강도만 받는다(google 은 low~high), P14 에서 모델별 강도 표로 바꿀 때 다시 본다.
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

/// 저장 경계 검사: 목록 밖 모델, 지원하지 않는 강도, 강도를 지원하는데 비운 값 = E_FORMAT.
/// 모델 null 은 `CLI 기본값`, codex·목록을 읽은 agy 는 `CLI 기본값` 이 없어 기본 모델(`normalize` 와 같은 값).
/// claude 는 `CLI 기본값` 이 없고 null 도 E_FORMAT(spec F18 무결성).
pub(crate) fn validate(
    id: &str,
    model: Option<&str>,
    effort: Option<&str>,
) -> Result<ModelChoice, AppError> {
    let cat = catalog(id);
    let format = |field, example| {
        AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
    };
    let model = match model {
        None if id == "claude" => return Err(format("model", "claude-sonnet-5-5")),
        None => default_model(id),
        Some(m) => Some(find_model(id, m).ok_or_else(|| format("model", "L_AI_MODEL_DEFAULT"))?),
    };
    let effort = match effort {
        None if cat.efforts.is_empty() => None,
        e => {
            let example = if cat.efforts.is_empty() {
                "null"
            } else {
                "low"
            };
            Some(
                e.and_then(|e| find_effort(cat, e))
                    .ok_or_else(|| format("effort", example))?,
            )
        }
    };
    Ok(ModelChoice { model, effort })
}

/// 기본 모델·강도가 정해진 연결(spec F2: agy 2026-12-16·codex 2026-12-17, F18: claude 2026-12-17 사용자 확정).
/// 그 밖은 `CLI 기본값`·낮음.
const LISTED_DEFAULTS: [(&str, &str, Effort); 3] = [
    ("claude", "claude-sonnet-5-5", Effort::High),
    ("codex", "gpt-6-luna", Effort::Medium),
    ("agy", "gemini-4-hydrogen-medium", Effort::Low),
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
/// 비었거나 지원하지 않는 강도는 기본(표의 값, 없으면 낮음 — 그 연결이 지원할 때만, 아니면 None).
pub(crate) fn normalize(id: &str, model: Option<&str>, effort: Option<&str>) -> ModelChoice {
    let cat = catalog(id);
    let want = (LISTED_DEFAULTS.iter().find(|(c, ..)| *c == id)).map_or(Effort::Low, |d| d.2);
    let default = cat.efforts.contains(&want).then_some(want);
    ModelChoice {
        model: (model.and_then(|m| find_model(id, m))).or_else(|| default_model(id)),
        effort: effort.and_then(|e| find_effort(cat, e)).or(default),
    }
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

fn find_effort(cat: Catalog, e: &str) -> Option<Effort> {
    cat.efforts.iter().copied().find(|x| x.as_str() == e)
}

/// 그 제공자의 모델·강도 CLI 인자. 선택값을 인자로 받아 호출자(jobs)가 요청마다 덮어쓸 수 있다.
pub(crate) fn args(id: &str, choice: &ModelChoice) -> Vec<OsString> {
    match id {
        "claude" => super::claude::model_args(choice),
        "codex" => super::codex::model_args(&ModelChoice {
            effort: (choice.effort).map(|e| lowered(&supported(id, choice.model), e)),
            ..*choice
        }),
        "agy" => super::agy::model_args(choice),
        _ => Vec::new(),
    }
}

/// CLI 가 준 그 모델의 지원 강도. 예비 고정 목록 모델·재시작 뒤 아직 안 읽음이면 빈 목록(강도 정보 없음).
fn supported(id: &str, model: Option<&str>) -> Vec<Effort> {
    (model.and_then(|m| fetched::efforts(id).remove(m))).unwrap_or_default()
}

/// 화면 강도 칸은 모든 모델에 공통이라, 모델이 지원하지 않는 강도는 지원 강도 중 그보다 낮은 것 가운데 가장 높은 값
/// (없으면 지원 강도 첫 값)으로 보낸다. 강도 정보가 없으면 그대로(spec F2 2026-12-17).
fn lowered(levels: &[Effort], e: Effort) -> Effort {
    if levels.contains(&e) {
        return e;
    }
    let below = levels.iter().copied().filter(|&l| l < e).max();
    below.or(levels.first().copied()).unwrap_or(e)
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
