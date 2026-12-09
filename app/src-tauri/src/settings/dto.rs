// settings 화면 DTO `AiOverview`·`ProviderRowDto` 와 ai 값 → 화면 문자열 변환(commands.rs 의 하위 모듈).
// 키 원문은 DTO 타입에 칸이 없다(끝 4자리만).
use serde::Serialize;

use crate::ai::model::{self, Effort};
use crate::ai::{AuthKind, Dot, Login, Plan};
use crate::settings::{AuthMode, Prefs};

/// 설정 창 전체. 첫 확인 전이면 rows 의 login `checking`·dot `gray`, badge `checking`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AiOverview {
    pub(super) rows: Vec<ProviderRowDto>,
    pub(super) order: Vec<String>,
    /// `checking` | `none` | `provider`(기본 제공자 id 는 `default_provider`).
    pub(super) badge: &'static str,
    pub(super) default_provider: Option<&'static str>,
}

/// 제공자 한 행(기능 표 순서). login `loggedIn`|`expired`|`loggedOut`|`checkFailed`|`checking`,
/// plan `free`|`paid`|`unknown`, auth `account`|`apiKey`, dot `green`|`red`|`gray`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProviderRowDto {
    pub(super) id: &'static str,
    pub(super) display_name: &'static str,
    pub(super) installed: bool,
    pub(super) login: &'static str,
    pub(super) plan: &'static str,
    pub(super) image_input: bool,
    pub(super) auth: AuthMode,
    /// 키 방식 지원 = 그 제공자 spec 의 `key_env` 가 Some(false 면 화면이 키 입력 대신 안내).
    pub(super) key_supported: bool,
    /// 키 없음 = None. 4자 이하 키는 빈 문자열(전부 가림).
    pub(super) key_last4: Option<String>,
    /// 저장한 키가 잠겨 읽을 수 없음(Linux 키링, `key_last4` 는 None). 인증 방식과 무관하다.
    pub(super) key_locked: bool,
    /// 사용 불가 이유 `notInstalled`|`keyMissing`|`keyLocked`|`checkFailed`|`expired`|`loggedOut`|`freePlan`.
    /// 사용 가능하거나 첫 확인 전이면 None.
    pub(super) unusable_reason: Option<&'static str>,
    pub(super) dot: &'static str,
    pub(super) choice: ChoiceDto,
}

/// 모델·추론 강도 칸: 현재 값과 고를 수 있는 목록. model null = `CLI 기본값`(목록 `models` 에는 없음, 화면이 맨 위에 붙임),
/// effort `low`|`medium`|`high`|`xhigh`|`max`, null = 지원 안 함(`efforts` 가 빔).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChoiceDto {
    pub(super) model: Option<&'static str>,
    pub(super) effort: Option<Effort>,
    pub(super) models: &'static [&'static str],
    pub(super) efforts: &'static [Effort],
}

pub(super) fn choice_dto(id: &str, prefs: &Prefs) -> ChoiceDto {
    let (now, cat) = (prefs.choice(id), model::catalog(id));
    ChoiceDto {
        model: now.model,
        effort: now.effort,
        models: cat.models,
        efforts: cat.efforts,
    }
}

pub(super) fn auth_kind(m: AuthMode) -> AuthKind {
    match m {
        AuthMode::Account => AuthKind::Account,
        AuthMode::ApiKey => AuthKind::ApiKey,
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
