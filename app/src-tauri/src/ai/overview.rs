// ai overview: 연결 8종 상태·자동 대상·배지·재시도 대상(순수, spec F12 표·D3·D4) + 단계 5 의 3제공자 판정(spec F2,
// settings·jobs 가 P6·P23 까지 씀). 설정 타입을 모른다: 호출자가 우선순위·쓰지 않음·키 상태를 이 입력으로 바꿔 넘긴다.
use super::conn::{Conn, Group, Transport, CONNS};
use super::keys::KeyState;
use super::provider::{Login, Plan};
use super::status::StatusRow;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthKind {
    Account,
    ApiKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dot {
    Green,
    Red,
    Gray,
}

/// `AI: 확인 중` · `AI: 없음` · `AI: <기본 제공자>`(id).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Badge {
    Checking,
    None,
    Provider(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Overview {
    /// 상태 행 순서대로 (id, 점 색). 첫 확인 전이면 빈 목록.
    pub dots: Vec<(&'static str, Dot)>,
    pub badge: Badge,
}

/// 사용 불가 이유(`usable` 이 보는 순서대로).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unusable {
    NotInstalled,
    KeyMissing,
    KeyLocked,
    CheckFailed,
    Expired,
    LoggedOut,
    FreePlan,
}

impl Unusable {
    /// 오류 params·화면으로 넘길 이유 코드(문구는 messages.ko.json 몫).
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::NotInstalled => "notInstalled",
            Self::KeyMissing => "keyMissing",
            Self::KeyLocked => "keyLocked",
            Self::CheckFailed => "checkFailed",
            Self::Expired => "expired",
            Self::LoggedOut => "loggedOut",
            Self::FreePlan => "freePlan",
        }
    }
}

/// `rows` 가 None 이면 첫 확인 전(`Badge::Checking`). `auth`·`keys` 에 없는 id 는 계정 로그인·키 없음.
pub(crate) fn compute(
    rows: Option<&[StatusRow]>,
    order: &[String],
    auth: &BTreeMap<String, AuthKind>,
    keys: &BTreeMap<String, KeyState>,
) -> Overview {
    let Some(rows) = rows else {
        return Overview {
            dots: Vec::new(),
            badge: Badge::Checking,
        };
    };
    let check = |r: &StatusRow| usable(r, auth.get(r.id).copied(), keys.get(r.id).copied());
    let default = order
        .iter()
        .find_map(|id| rows.iter().find(|r| r.id == id && check(r).is_ok()));
    Overview {
        dots: rows.iter().map(|r| (r.id, dot(check(r)))).collect(),
        badge: default.map_or(Badge::None, |r| Badge::Provider(r.id)),
    }
}

/// 사용 가능 판정(spec F2 출력 칸, 이유는 점 색 순서대로 첫 번째). `auth`·`key` 가 None 이면 계정 로그인·키 없음.
/// API 키 방식은 키를 읽을 수 있어야 하고(계정 로그인으로 바꿔 보지 않음), 확인 실패면 키가 있어도 사용 불가.
pub(crate) fn usable(
    row: &StatusRow,
    auth: Option<AuthKind>,
    key: Option<KeyState>,
) -> Result<(), Unusable> {
    if auth != Some(AuthKind::ApiKey) {
        return account(row);
    }
    match key.unwrap_or(KeyState::Missing) {
        _ if !row.installed => Err(Unusable::NotInstalled),
        KeyState::Missing => Err(Unusable::KeyMissing),
        KeyState::Locked => Err(Unusable::KeyLocked),
        _ if row.login == Login::CheckFailed => Err(Unusable::CheckFailed),
        KeyState::Readable => Ok(()),
    }
}

/// CLI 계정 로그인 판정(F2·F12 공통).
fn account(row: &StatusRow) -> Result<(), Unusable> {
    match row.login {
        _ if !row.installed => Err(Unusable::NotInstalled),
        Login::CheckFailed => Err(Unusable::CheckFailed),
        Login::Expired => Err(Unusable::Expired),
        Login::LoggedOut => Err(Unusable::LoggedOut),
        Login::LoggedIn if free_plan_blocked(row) => Err(Unusable::FreePlan),
        Login::LoggedIn => Ok(()),
    }
}

/// 무료 계정 로그인으로 쓸 수 없는 제공자는 Claude 뿐(spec F2). 계정 `알 수 없음` 은 막지 않는다.
fn free_plan_blocked(row: &StatusRow) -> bool {
    row.id == "claude" && row.plan == Plan::Free
}

fn dot(usable: Result<(), Unusable>) -> Dot {
    use Unusable::*;
    match usable {
        Ok(()) => Dot::Green,
        Err(NotInstalled | LoggedOut) => Dot::Gray,
        Err(KeyMissing | KeyLocked | CheckFailed | Expired | FreePlan) => Dot::Red,
    }
}

/// 구독 카드 상태 9종(spec F12 표). 문구는 화면 몫.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
pub(crate) enum SubState {
    Checking,
    NotInstalled,
    LoginNeeded,
    LoggingIn,
    Connected,
    NotSubscription,
    CheckFailed,
    FreeBlocked,
    Disabled,
}

/// 구독 카드·배지 점 색(spec F12 표). 단계 5 의 3색 `Dot` 은 settings 화면 값이 P6 까지 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
pub(crate) enum Lamp {
    Gray,
    Blue,
    Green,
    Yellow,
    Red,
}

#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
impl SubState {
    pub(crate) fn lamp(self) -> Lamp {
        match self {
            Self::Checking | Self::NotInstalled | Self::LoginNeeded | Self::Disabled => Lamp::Gray,
            Self::LoggingIn => Lamp::Blue,
            Self::Connected => Lamp::Green,
            Self::NotSubscription => Lamp::Yellow,
            Self::CheckFailed | Self::FreeBlocked => Lamp::Red,
        }
    }

    /// 자동 선택 후보(`연결됨`만, D4).
    pub(crate) fn auto(self) -> bool {
        self == Self::Connected
    }

    /// 생성·편집기에서 직접 고를 수 있음.
    pub(crate) fn direct(self) -> bool {
        matches!(self, Self::Connected | Self::NotSubscription)
    }
}

/// 연결 상태 계산 입력.
#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
pub(crate) struct Inputs<'a> {
    /// CLI 상태 행. None = 첫 확인 전.
    pub rows: Option<&'a [StatusRow]>,
    /// 키링 항목 상태(연결 id → 상태): API 키 3개·OpenRouter 는 키, chatgpt 는 갱신 토큰. 없는 id 는 `Missing`.
    pub keys: &'a BTreeMap<String, KeyState>,
    /// CLI 가 구독이 아닌 방식(API 키 등)으로 로그인한 연결 id.
    pub non_sub: &'a [&'a str],
    /// 로그인 중인 연결(로그인 세션은 하나).
    pub logging_in: Option<&'a str>,
    /// '이 앱에서 쓰지 않음' 연결 id.
    pub disabled: &'a [String],
    /// 구독 우선순위(settings 가 정규화한 구독 id 목록, V-3).
    pub order: &'a [String],
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
pub(crate) struct Board {
    /// 구독 (id, 상태), 우선순위 순.
    pub subs: Vec<(&'static str, SubState)>,
    /// API 키 3개·OpenRouter (id, 키 상태), 표 순서(Anthropic→OpenAI→Google→OpenRouter).
    pub keys: Vec<(&'static str, KeyState)>,
    /// 자동 대상 = 우선순위 순 구독 중 `연결됨` 첫 번째(키·OpenRouter·구독이 아닌 방식 제외, `lead`).
    pub auto: Option<&'static str>,
    /// 키링 잠김(잠금 풀기 대상). 그동안 키 연결·ChatGPT·OpenRouter 는 못 쓴다(F12 예외).
    pub locked: bool,
}

#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
pub(crate) fn board(inp: &Inputs) -> Board {
    let subs: Vec<_> = (inp.order.iter())
        .filter_map(|id| CONNS.iter().find(|c| c.group == Group::Sub && c.id == id))
        .map(|c| (c.id, sub_state(c, inp)))
        .collect();
    let keys = (CONNS.iter().filter(|c| c.group != Group::Sub))
        .map(|c| (c.id, key_state(inp.keys, c.id)))
        .collect();
    let auto = match lead(&subs) {
        Badge::Provider(id) => Some(id),
        _ => None,
    };
    Board {
        auto,
        subs,
        keys,
        locked: inp.keys.values().any(|k| *k == KeyState::Locked),
    }
}

/// 우선순위상 첫 `연결됨` 구독. 그보다 앞에 `확인 중` 구독이 있으면 정하지 않고 `Checking`
/// (확인이 끝나며 자동 대상·배지가 바뀌어 보이는 것을 막음, 메인 결정 2026-12-10).
#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
fn lead(subs: &[(&'static str, SubState)]) -> Badge {
    let first = subs
        .iter()
        .find(|(_, s)| s.auto() || *s == SubState::Checking);
    match first {
        Some(&(id, SubState::Connected)) => Badge::Provider(id),
        Some(_) => Badge::Checking,
        None => Badge::None,
    }
}

#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
impl Board {
    /// 배지 `AI: <자동 대상>`·`AI: 확인 중`·`AI: 없음` + 구독 점(우선순위 순).
    pub(crate) fn badge(&self) -> (Badge, Vec<Lamp>) {
        let lamps = self.subs.iter().map(|(_, s)| s.lamp()).collect();
        (lead(&self.subs), lamps)
    }

    /// `다른 제공자로 재시도` 대상(D3, F6): `current` 를 뺀 우선순위상 `연결됨` 구독 → `구독이 아닌 방식으로 로그인됨`
    /// 구독 → 키 있는 API 키 연결(Anthropic→OpenAI→Google) → OpenRouter. 없으면 None.
    pub(crate) fn retry_target(&self, current: &str) -> Option<&'static str> {
        let sub = |want: SubState| (self.subs.iter()).find(|(id, s)| *id != current && *s == want);
        let key = || (self.keys.iter()).find(|(id, k)| *id != current && *k == KeyState::Readable);
        (sub(SubState::Connected).or_else(|| sub(SubState::NotSubscription)))
            .map(|e| e.0)
            .or_else(|| key().map(|e| e.0))
    }
}

/// 우선순위: 쓰지 않음 → 로그인 중 → 전송별 판정.
#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
fn sub_state(c: &Conn, inp: &Inputs) -> SubState {
    if inp.disabled.iter().any(|d| d == c.id) {
        return SubState::Disabled;
    }
    if inp.logging_in == Some(c.id) {
        return SubState::LoggingIn;
    }
    if c.transport == Transport::Http {
        // ChatGPT: 키링이 잠겨 갱신 토큰을 못 읽으면 `확인 못 함`(빨강, 잠금 풀기 — 2026-12-10 사용자 확정).
        return match key_state(inp.keys, c.id) {
            KeyState::Readable => SubState::Connected,
            KeyState::Missing => SubState::LoginNeeded,
            KeyState::Locked => SubState::CheckFailed,
        };
    }
    let Some(row) = inp.rows.and_then(|rows| rows.iter().find(|r| r.id == c.id)) else {
        return SubState::Checking;
    };
    match account(row) {
        Ok(()) if inp.non_sub.contains(&c.id) => SubState::NotSubscription,
        Ok(()) => SubState::Connected,
        Err(Unusable::NotInstalled) => SubState::NotInstalled,
        Err(Unusable::Expired | Unusable::LoggedOut) => SubState::LoginNeeded,
        Err(Unusable::FreePlan) => SubState::FreeBlocked,
        Err(_) => SubState::CheckFailed,
    }
}

#[cfg_attr(not(test), expect(dead_code, reason = "P6·P23 이 호출"))]
fn key_state(keys: &BTreeMap<String, KeyState>, id: &str) -> KeyState {
    keys.get(id).copied().unwrap_or(KeyState::Missing)
}

#[cfg(test)]
#[path = "overview_tests.rs"]
mod tests;
