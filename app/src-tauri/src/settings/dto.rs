// settings 화면 DTO `AiOverview` 와 ai 값 → 화면 문자열 변환(commands.rs 의 하위 모듈).
// 키 원문은 DTO 타입에 칸이 없다(끝 4자리만).
use std::collections::BTreeMap;

use serde::Serialize;

use crate::ai::conn::{Group, Transport};
use crate::ai::model::{self, Effort};
use crate::ai::{catalog, fetched};
use crate::ai::{Badge, Lamp, SubState};
use crate::settings::{General, Prefs, UsagePrefs};

/// 설정 창 전체. 첫 확인 전이면 구독 state `checking`, connBadge state `checking`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AiOverview {
    /// 구독 우선순위 3개.
    pub(super) order: Vec<String>,
    /// 기본 AI(연결 7종 id, 안 골랐으면 null, F22).
    pub(super) default: Option<String>,
    pub(super) usage: UsagePrefs,
    pub(super) general: General,
    /// 이번 세션에 모델 목록 조회가 실패한 연결 id(연결 표 순서). 화면은 그 연결 목록에 회색 안내.
    pub(super) models_failed: Vec<&'static str>,
    #[serde(flatten)]
    pub(super) board: BoardDto,
}

/// 연결 7종 칸(`AiOverview` 에 펼쳐 실림).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BoardDto {
    /// 연결 7종(표 순서).
    pub(super) conns: Vec<ConnRowDto>,
    /// '이 앱에서 쓰지 않음' 구독 id.
    pub(super) disabled: Vec<String>,
    /// 자동 대상(우선순위상 첫 `connected` 구독). 앞 순위가 확인 중이거나 없으면 null.
    pub(super) auto: Option<&'static str>,
    pub(super) conn_badge: ConnBadgeDto,
    /// 키링 잠김(잠금 풀기 대상).
    pub(super) key_locked: bool,
}

/// 연결 한 행. 구독만 state(9종 `checking`|`notInstalled`|`loginNeeded`|`loggingIn`|`connected`|`notSubscription`|
/// `checkFailed`|`freeBlocked`|`disabled`)·lamp(`gray`|`blue`|`green`|`yellow`|`red`)가 있고, 키·무료 연결은 null.
/// keyLast4 는 API 키 연결만(4자 이하 키는 빈 문자열), keyLocked 는 키링 항목을 가진 연결만 true 가 될 수 있다.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConnRowDto {
    pub(super) id: &'static str,
    pub(super) group: Group,
    pub(super) transport: Transport,
    pub(super) state: Option<&'static str>,
    pub(super) lamp: Option<&'static str>,
    /// 자동 선택 후보.
    pub(super) auto: bool,
    /// 생성·편집기에서 직접 고를 수 있음.
    pub(super) direct: bool,
    pub(super) key_last4: Option<String>,
    pub(super) key_locked: bool,
    pub(super) image_input: bool,
    pub(super) choice: ChoiceDto,
}

/// 배지: state `checking`|`conn`(자동 대상 = `AiOverview.auto`)|`none`, dots = 구독 점(우선순위 순).
#[derive(Debug, Serialize)]
pub(crate) struct ConnBadgeDto {
    pub(super) state: &'static str,
    pub(super) dots: Vec<SubDotDto>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SubDotDto {
    pub(super) id: &'static str,
    pub(super) lamp: &'static str,
}

/// 모델·추론 강도 칸: 현재 값과 고를 수 있는 목록. model null = `CLI 기본값`(목록 `models` 에는 없음, 화면이 맨 위에 붙임),
/// cliDefault false = `CLI 기본값` 선택지 없음(목록을 읽은 agy, spec F2 2026-12-16 — model 은 늘 목록 안 값).
/// effort `low`|`medium`|`high`|`xhigh`|`max`, null = 지원 안 함(`efforts` 가 빔).
/// models = `model::models`: 고정 목록 순서 그대로 + 고정 목록에 없는 조회 모델(HTTP 연결 이름순, V-9), CLI 연결은
/// 읽은 목록이 있으면 그 목록만(CLI 출력 순서). shorts = models 중 고정 모델 → 짧은 이름(catalog.json), CLI 가 준
/// 표시 이름(agy·codex)이 앞선다. 없는 ID 는 화면이 ID 를 쓴다(F12).
/// effortsByModel = models 각각의 지원 강도(키 집합 = models, F18). `efforts` 는 화면이 옮겨 갈 때까지 둔다.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChoiceDto {
    pub(super) model: Option<&'static str>,
    pub(super) cli_default: bool,
    pub(super) effort: Option<Effort>,
    pub(super) models: Vec<&'static str>,
    pub(super) efforts: &'static [Effort],
    pub(super) efforts_by_model: BTreeMap<&'static str, Vec<Effort>>,
    pub(super) shorts: BTreeMap<&'static str, String>,
}

pub(super) fn choice_dto(id: &str, prefs: &Prefs) -> ChoiceDto {
    let (now, models) = (prefs.choice(id), model::models(id));
    let mut shorts: BTreeMap<_, _> = (catalog::models(id).iter())
        .map(|m| (m.id, m.short.to_owned()))
        .collect();
    let mut read = BTreeMap::new();
    // 등록부가 없는 연결은 읽지 않는다(build 가 연결마다 등록부를 한 번만 읽게).
    if fetched::listed(id) {
        shorts.extend(fetched::names(id));
        shorts.retain(|m, _| models.contains(m));
        read = fetched::efforts(id);
    }
    ChoiceDto {
        model: now.model,
        cli_default: model::cli_default(id),
        effort: now.effort,
        efforts_by_model: efforts_by_model(id, &models, &read),
        models,
        efforts: model::catalog(id).efforts,
        shorts,
    }
}

/// 모델별 강도(F18): 규칙은 `model::model_efforts`(저장·요청 경계와 같은 원천).
pub(super) fn efforts_by_model(
    id: &str,
    models: &[&'static str],
    read: &BTreeMap<&str, Vec<Effort>>,
) -> BTreeMap<&'static str, Vec<Effort>> {
    (models.iter())
        .map(|&m| (m, model::model_efforts(id, Some(m), read)))
        .collect()
}

pub(super) fn state_str(s: SubState) -> &'static str {
    match s {
        SubState::Checking => "checking",
        SubState::NotInstalled => "notInstalled",
        SubState::LoginNeeded => "loginNeeded",
        SubState::LoggingIn => "loggingIn",
        SubState::Connected => "connected",
        SubState::NotSubscription => "notSubscription",
        SubState::CheckFailed => "checkFailed",
        SubState::FreeBlocked => "freeBlocked",
        SubState::Disabled => "disabled",
    }
}

pub(super) fn lamp_str(l: Lamp) -> &'static str {
    match l {
        Lamp::Gray => "gray",
        Lamp::Blue => "blue",
        Lamp::Green => "green",
        Lamp::Yellow => "yellow",
        Lamp::Red => "red",
    }
}

pub(super) fn badge_str(b: Badge) -> &'static str {
    match b {
        Badge::Checking => "checking",
        Badge::None => "none",
        Badge::Provider(_) => "conn",
    }
}
