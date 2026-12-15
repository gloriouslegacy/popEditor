// settings 화면 DTO `AiOverview`·`ProviderRowDto` 와 ai 값 → 화면 문자열 변환(commands.rs 의 하위 모듈).
// 키 원문은 DTO 타입에 칸이 없다(끝 4자리만).
use serde::Serialize;

use crate::ai::conn::{Group, Transport, CONNS};
use crate::ai::fetched;
use crate::ai::model::{self, Effort};
use crate::ai::{Badge, Dot, Lamp, Login, Plan, SubState};
use crate::settings::{General, Prefs, UsagePrefs};

/// 설정 창 전체. 첫 확인 전이면 rows 의 login `checking`·dot `gray`, badge `checking`.
/// rows·badge·defaultProvider 는 단계 5 화면(CLI 3행)용, 화면 발주가 conns·connBadge 로 옮기면 지운다.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AiOverview {
    pub(super) rows: Vec<ProviderRowDto>,
    /// 구독 우선순위 3개.
    pub(super) order: Vec<String>,
    pub(super) usage: UsagePrefs,
    pub(super) general: General,
    /// `checking` | `none` | `provider`(기본 제공자 id 는 `default_provider`).
    pub(super) badge: &'static str,
    pub(super) default_provider: Option<&'static str>,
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

/// 제공자 한 행(기능 표 순서). login `loggedIn`|`expired`|`loggedOut`|`checkFailed`|`checking`,
/// plan `free`|`paid`|`unknown`, dot `green`|`red`|`gray`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProviderRowDto {
    pub(super) id: &'static str,
    pub(super) display_name: &'static str,
    pub(super) installed: bool,
    pub(super) login: &'static str,
    pub(super) plan: &'static str,
    pub(super) image_input: bool,
    /// 같은 키링 항목을 쓰는 키 연결이 있음(agy 는 false, 화면이 키 입력 대신 안내).
    pub(super) key_supported: bool,
    /// 키 없음 = None. 4자 이하 키는 빈 문자열(전부 가림).
    pub(super) key_last4: Option<String>,
    /// 저장한 키가 잠겨 읽을 수 없음(Linux 키링, `key_last4` 는 None).
    pub(super) key_locked: bool,
    /// 사용 불가 이유 `notInstalled`|`checkFailed`|`expired`|`loggedOut`|`freePlan`.
    /// 사용 가능하거나 첫 확인 전이면 None.
    pub(super) unusable_reason: Option<&'static str>,
    pub(super) dot: &'static str,
    pub(super) choice: ChoiceDto,
}

/// 모델·추론 강도 칸: 현재 값과 고를 수 있는 목록. model null = `CLI 기본값`(목록 `models` 에는 없음, 화면이 맨 위에 붙임),
/// effort `low`|`medium`|`high`|`xhigh`|`max`, null = 지원 안 함(`efforts` 가 빔).
/// models = 고정 목록 순서 그대로 + 고정 목록에 없는 조회 모델 이름순(HTTP 연결만, V-9).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChoiceDto {
    pub(super) model: Option<&'static str>,
    pub(super) effort: Option<Effort>,
    pub(super) models: Vec<&'static str>,
    pub(super) efforts: &'static [Effort],
}

pub(super) fn choice_dto(id: &str, prefs: &Prefs) -> ChoiceDto {
    let (now, cat) = (prefs.choice(id), model::catalog(id));
    let mut models = cat.models.to_vec();
    // 옛 CLI 행과 CLI 연결은 등록부가 늘 비어 읽지 않는다(build 가 연결마다 등록부를 한 번만 읽게).
    if CONNS
        .iter()
        .any(|c| c.id == id && c.transport == Transport::Http)
    {
        let fetched = fetched::ids(id).into_iter();
        models.extend(fetched.filter(|m| !cat.models.contains(m)));
    }
    ChoiceDto {
        model: now.model,
        effort: now.effort,
        models,
        efforts: cat.efforts,
    }
}

pub(super) fn login_str(l: Login) -> &'static str {
    match l {
        Login::LoggedIn => "loggedIn",
        Login::Expired => "expired",
        Login::LoggedOut => "loggedOut",
        Login::CheckFailed => "checkFailed",
    }
}

pub(super) fn plan_str(p: Plan) -> &'static str {
    match p {
        Plan::Free => "free",
        Plan::Paid => "paid",
        Plan::Unknown => "unknown",
    }
}

pub(super) fn dot_str(d: Dot) -> &'static str {
    match d {
        Dot::Green => "green",
        Dot::Red => "red",
        Dot::Gray => "gray",
    }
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

/// 단계 5 배지 칸 (`badge`, `defaultProvider`).
pub(super) fn old_badge(b: Badge) -> (&'static str, Option<&'static str>) {
    match b {
        Badge::Checking => ("checking", None),
        Badge::None => ("none", None),
        Badge::Provider(id) => ("provider", Some(id)),
    }
}

pub(super) fn badge_str(b: Badge) -> &'static str {
    match b {
        Badge::Checking => "checking",
        Badge::None => "none",
        Badge::Provider(_) => "conn",
    }
}
