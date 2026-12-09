// ai overview: 상태 행 + 인증 방식 → 기본 제공자·점 색·배지(순수, spec F2 출력 칸).
// 설정 타입(settings::Prefs)을 모른다: 호출자가 우선순위·인증 방식·키 상태를 이 입력으로 바꿔 넘긴다.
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
    let api_key = auth == Some(AuthKind::ApiKey);
    match (row.login, key.unwrap_or(KeyState::Missing)) {
        _ if !row.installed => Err(Unusable::NotInstalled),
        (_, KeyState::Missing) if api_key => Err(Unusable::KeyMissing),
        (_, KeyState::Locked) if api_key => Err(Unusable::KeyLocked),
        (Login::CheckFailed, _) => Err(Unusable::CheckFailed),
        _ if api_key => Ok(()),
        (Login::Expired, _) => Err(Unusable::Expired),
        (Login::LoggedOut, _) => Err(Unusable::LoggedOut),
        (Login::LoggedIn, _) if free_plan_blocked(row) => Err(Unusable::FreePlan),
        (Login::LoggedIn, _) => Ok(()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use KeyState::{Locked, Missing, Readable};
    use Login::{CheckFailed, Expired, LoggedIn, LoggedOut};
    use Plan::{Free, Paid, Unknown};

    const ORDER: [&str; 3] = ["claude", "codex", "agy"];

    fn row(id: &'static str, installed: bool, login: Login, plan: Plan) -> StatusRow {
        StatusRow {
            id,
            installed,
            login,
            plan,
            image_input: id != "agy",
        }
    }

    /// `api` 에 든 id 만 API 키 방식이고 그 키 상태를 가진다. 나머지는 계정 로그인.
    fn run(rows: Option<&[StatusRow]>, order: &[&str], api: &[(&str, KeyState)]) -> Overview {
        let auth = api.iter().map(|(id, _)| (id.to_string(), AuthKind::ApiKey));
        let keys = api.iter().map(|(id, key)| (id.to_string(), *key));
        let order: Vec<String> = order.iter().map(|s| s.to_string()).collect();
        compute(rows, &order, &auth.collect(), &keys.collect())
    }

    #[test]
    fn t2_1_spec_example_expired_missing_free_picks_agy() {
        let rows = [
            row("claude", true, Expired, Paid),
            row("codex", false, LoggedOut, Unknown),
            row("agy", true, LoggedIn, Free),
        ];
        let got = run(Some(&rows), &ORDER, &[]);
        assert_eq!(got.badge, Badge::Provider("agy"));
        let want = [
            ("claude", Dot::Red),
            ("codex", Dot::Gray),
            ("agy", Dot::Green),
        ];
        assert_eq!(got.dots, want);
    }

    #[test]
    fn t2_1_free_account_blocks_only_claude_account_login() {
        let rows = ORDER.map(|id| row(id, true, LoggedIn, Free));
        let got = run(Some(&rows), &ORDER, &[]);
        assert_eq!(got.badge, Badge::Provider("codex"));
        let want = [
            ("claude", Dot::Red),
            ("codex", Dot::Green),
            ("agy", Dot::Green),
        ];
        assert_eq!(got.dots, want);
        let keyed = run(Some(&rows), &ORDER, &[("claude", Readable)]);
        assert_eq!(keyed.badge, Badge::Provider("claude"));
    }

    #[test]
    fn none_installed_is_badge_none() {
        let rows = ORDER.map(|id| row(id, false, LoggedOut, Unknown));
        let got = run(Some(&rows), &ORDER, &[]);
        assert_eq!(got.badge, Badge::None);
        assert!(got.dots.iter().all(|(_, d)| *d == Dot::Gray));
    }

    #[test]
    fn before_first_check_is_checking() {
        let got = run(None, &ORDER, &[]);
        assert_eq!((got.badge, got.dots.len()), (Badge::Checking, 0));
    }

    #[test]
    fn t2_1_api_key_mode_needs_readable_key_and_never_falls_back_to_login() {
        for login in [LoggedIn, LoggedOut, Expired] {
            let rows = [
                row("claude", true, login, Paid),
                row("codex", true, LoggedIn, Paid),
            ];
            for (key, default, dot) in [
                (Readable, "claude", Dot::Green),
                (Missing, "codex", Dot::Red),
                (Locked, "codex", Dot::Red),
            ] {
                let got = run(Some(&rows), &ORDER, &[("claude", key)]);
                assert_eq!(got.badge, Badge::Provider(default), "{login:?} {key:?}");
                assert_eq!(got.dots[0], ("claude", dot), "{login:?} {key:?}");
            }
        }
    }

    /// 계정 로그인 방식은 저장한 키가 잠겨도 그대로다.
    #[test]
    fn locked_key_does_not_affect_account_login() {
        let r = row("claude", true, LoggedIn, Paid);
        assert_eq!(usable(&r, Some(AuthKind::Account), Some(Locked)), Ok(()));
    }

    #[test]
    fn api_key_with_key_but_check_failed_is_not_default() {
        let rows = [
            row("claude", true, CheckFailed, Paid),
            row("codex", true, LoggedIn, Paid),
        ];
        let got = run(Some(&rows), &ORDER, &[("claude", Readable)]);
        assert_eq!(got.badge, Badge::Provider("codex"));
        assert_eq!(got.dots[0], ("claude", Dot::Red));
        let alone = run(Some(&rows[..1]), &ORDER, &[("claude", Readable)]);
        assert_eq!(alone.badge, Badge::None);
    }

    #[test]
    fn order_decides_default_among_usable() {
        let rows = ORDER.map(|id| row(id, true, LoggedIn, Paid));
        let got = run(Some(&rows), &["agy", "claude", "codex"], &[]);
        assert_eq!(got.badge, Badge::Provider("agy"));
    }

    #[test]
    fn t2_1_claude_dot_color_by_state() {
        // (설치, 로그인, 계정, API 키 방식+읽을 수 있는 키) → 점 색.
        let table = [
            (false, LoggedIn, Paid, false, Dot::Gray),
            (false, LoggedOut, Unknown, false, Dot::Gray),
            (false, Expired, Unknown, true, Dot::Gray),
            (false, CheckFailed, Free, true, Dot::Gray),
            (true, LoggedIn, Free, false, Dot::Red),
            (true, LoggedIn, Paid, false, Dot::Green),
            (true, LoggedIn, Unknown, false, Dot::Green),
            (true, LoggedIn, Free, true, Dot::Green),
            (true, Expired, Paid, false, Dot::Red),
            (true, CheckFailed, Unknown, false, Dot::Red),
            (true, LoggedOut, Free, false, Dot::Gray),
            (true, Expired, Free, true, Dot::Green),
            (true, CheckFailed, Free, true, Dot::Red),
            (true, CheckFailed, Paid, true, Dot::Red),
            (true, LoggedOut, Free, true, Dot::Green),
        ];
        for (installed, login, plan, api, want) in table {
            let rows = [row("claude", installed, login, plan)];
            let keys: &[_] = if api { &[("claude", Readable)] } else { &[] };
            let got = run(Some(&rows), &ORDER, keys);
            let case = (installed, login, plan, api);
            assert_eq!(got.dots, [("claude", want)], "{case:?}");
        }
        // 미설치가 키보다 먼저다.
        let rows = [row("claude", false, LoggedOut, Unknown)];
        let got = run(Some(&rows), &ORDER, &[("claude", Locked)]);
        assert_eq!(got.dots, [("claude", Dot::Gray)]);
    }
}
