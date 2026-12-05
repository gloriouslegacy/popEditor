// ai overview: 상태 행 + 인증 방식 → 기본 제공자·점 색·배지(순수, spec F2 출력 칸).
// 설정 타입(settings::Prefs)을 모른다: 호출자가 우선순위·인증 방식·키 보유를 이 입력으로 바꿔 넘긴다.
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
    Yellow,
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

/// `rows` 가 None 이면 첫 확인 전(`Badge::Checking`). `auth`·`has_key` 에 없는 id 는 계정 로그인·키 없음.
/// API 키 방식이어도 키가 없으면 계정 로그인으로 본다(키 삭제 때 계정 로그인으로 되돌리는 규칙과 같은 결과).
pub(crate) fn compute(
    rows: Option<&[StatusRow]>,
    order: &[String],
    auth: &BTreeMap<String, AuthKind>,
    has_key: &BTreeMap<String, bool>,
) -> Overview {
    let Some(rows) = rows else {
        return Overview {
            dots: Vec::new(),
            badge: Badge::Checking,
        };
    };
    let api_key = |id: &str| {
        auth.get(id) == Some(&AuthKind::ApiKey) && has_key.get(id).copied().unwrap_or(false)
    };
    let default = order
        .iter()
        .find_map(|id| rows.iter().find(|r| r.id == id && usable(r, api_key(r.id))));
    Overview {
        dots: rows
            .iter()
            .map(|r| (r.id, dot(r, usable(r, api_key(r.id)), api_key(r.id))))
            .collect(),
        badge: default.map_or(Badge::None, |r| Badge::Provider(r.id)),
    }
}

/// 사용 가능 = 설치됨 그리고 확인 실패 아님 그리고 [로그인 됨 또는 인증 방식 API 키(`api_key` = API 키 방식이고 키 있음)].
/// 확인 실패(고장·무응답 CLI)는 API 키가 있어도 사용 불가(빨강).
pub(crate) fn usable(r: &StatusRow, api_key: bool) -> bool {
    r.installed && r.login != Login::CheckFailed && (r.login == Login::LoggedIn || api_key)
}

/// 사용 가능 여부를 먼저 본다(spec F2 점 색 규칙).
fn dot(row: &StatusRow, usable: bool, api_key: bool) -> Dot {
    match (usable, row.login) {
        (true, _) if api_key => Dot::Green,
        (true, _) if row.plan == Plan::Free => Dot::Yellow,
        (true, _) => Dot::Green,
        (false, _) if !row.installed => Dot::Gray,
        (false, Login::Expired | Login::CheckFailed) => Dot::Red,
        (false, Login::LoggedIn | Login::LoggedOut) => Dot::Gray,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// 인증 방식: `api` 에 든 id 만 API 키 방식이고 키도 있다(`keyless` 에 든 id 는 키 없음), 나머지는 계정 로그인.
    fn run(rows: Option<&[StatusRow]>, order: &[&str], api: &[&str], keyless: &[&str]) -> Overview {
        let kind = |id: &&str| {
            if api.contains(id) {
                AuthKind::ApiKey
            } else {
                AuthKind::Account
            }
        };
        let auth = order.iter().map(|id| (id.to_string(), kind(id)));
        let order: Vec<String> = order.iter().map(|s| s.to_string()).collect();
        let keys = api.iter().map(|id| (id.to_string(), !keyless.contains(id)));
        compute(rows, &order, &auth.collect(), &keys.collect())
    }

    #[test]
    fn spec_example_expired_missing_free_picks_agy() {
        let rows = [
            row("claude", true, Expired, Paid),
            row("codex", false, LoggedOut, Unknown),
            row("agy", true, LoggedIn, Free),
        ];
        let got = run(Some(&rows), &ORDER, &[], &[]);
        assert_eq!(got.badge, Badge::Provider("agy"));
        let want = [
            ("claude", Dot::Red),
            ("codex", Dot::Gray),
            ("agy", Dot::Yellow),
        ];
        assert_eq!(got.dots, want);
    }

    #[test]
    fn none_installed_is_badge_none() {
        let rows = ORDER.map(|id| row(id, false, LoggedOut, Unknown));
        let got = run(Some(&rows), &ORDER, &[], &[]);
        assert_eq!(got.badge, Badge::None);
        assert!(got.dots.iter().all(|(_, d)| *d == Dot::Gray));
    }

    #[test]
    fn before_first_check_is_checking() {
        let got = run(None, &ORDER, &[], &[]);
        assert_eq!((got.badge, got.dots.len()), (Badge::Checking, 0));
    }

    #[test]
    fn api_key_with_key_is_usable_even_logged_out() {
        let rows = [
            row("claude", true, LoggedOut, Unknown),
            row("codex", true, LoggedIn, Paid),
        ];
        let with_key = run(Some(&rows), &ORDER, &["claude"], &[]);
        assert_eq!(with_key.badge, Badge::Provider("claude"));
        assert_eq!(with_key.dots[0], ("claude", Dot::Green));
        // 키가 없으면 계정 로그인으로 본다 → 로그인 안 됨이라 사용 불가.
        let keyless = run(Some(&rows), &ORDER, &["claude"], &["claude"]);
        assert_eq!(keyless.badge, Badge::Provider("codex"));
        assert_eq!(keyless.dots[0], ("claude", Dot::Gray));
    }

    #[test]
    fn api_key_with_key_but_check_failed_is_not_default() {
        let rows = [
            row("claude", true, CheckFailed, Paid),
            row("codex", true, LoggedIn, Paid),
        ];
        let got = run(Some(&rows), &ORDER, &["claude"], &[]);
        assert_eq!(got.badge, Badge::Provider("codex"));
        assert_eq!(got.dots[0], ("claude", Dot::Red));
        let alone = run(Some(&rows[..1]), &ORDER, &["claude"], &[]);
        assert_eq!(alone.badge, Badge::None);
    }

    #[test]
    fn order_decides_default_among_usable() {
        let rows = ORDER.map(|id| row(id, true, LoggedIn, Paid));
        let got = run(Some(&rows), &["agy", "claude", "codex"], &[], &[]);
        assert_eq!(got.badge, Badge::Provider("agy"));
    }

    #[test]
    fn dot_color_for_every_combination() {
        // (설치, 로그인, 계정, API 키 방식+키 있음) → 점 색.
        let table = [
            (false, LoggedIn, Paid, false, Dot::Gray),
            (false, LoggedOut, Unknown, false, Dot::Gray),
            (false, Expired, Unknown, true, Dot::Gray),
            (false, CheckFailed, Free, true, Dot::Gray),
            (true, LoggedIn, Free, false, Dot::Yellow),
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
            let api_ids: &[&str] = if api { &["claude"] } else { &[] };
            let got = run(Some(&rows), &ORDER, api_ids, &[]);
            let case = (installed, login, plan, api);
            assert_eq!(got.dots, [("claude", want)], "{case:?}");
        }
    }
}
