// ai overview 테스트(overview.rs 의 `mod tests`): 연결 7종 상태·배지·재시도(F12).
use super::*;
use KeyState::{Locked, Readable};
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

/// F12 입력. 기본은 CLI 3개 모두 설치·유료 로그인, 키링 비어 있음, 기본 우선순위.
struct Given<'a> {
    rows: Option<Vec<StatusRow>>,
    keys: Vec<(&'a str, KeyState)>,
    non_sub: Vec<&'a str>,
    logging_in: Option<&'a str>,
    disabled: Vec<&'a str>,
    order: Vec<&'a str>,
}

fn given() -> Given<'static> {
    Given {
        rows: Some(ORDER.map(|id| row(id, true, LoggedIn, Paid)).to_vec()),
        keys: Vec::new(),
        non_sub: Vec::new(),
        logging_in: None,
        disabled: Vec::new(),
        order: ORDER.to_vec(),
    }
}

impl Given<'_> {
    fn row(mut self, id: &'static str, installed: bool, login: Login, plan: Plan) -> Self {
        let rows = self.rows.as_mut().expect("rows");
        rows.retain(|r| r.id != id);
        rows.push(row(id, installed, login, plan));
        self
    }

    fn board(&self) -> Board {
        let keys = self.keys.iter().map(|(id, k)| (id.to_string(), *k));
        let strings = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (disabled, order) = (strings(&self.disabled), strings(&self.order));
        board(&Inputs {
            rows: self.rows.as_deref(),
            keys: &keys.collect(),
            non_sub: &self.non_sub,
            logging_in: self.logging_in,
            disabled: &disabled,
            order: &order,
        })
    }
}

fn state(b: &Board, id: &str) -> SubState {
    b.subs.iter().find(|(s, _)| *s == id).expect("sub").1
}

const ALL_KEYS: [(&str, KeyState); 4] = [
    ("anthropic", Readable),
    ("openai", Readable),
    ("google", Readable),
    ("openrouter", Readable),
];

#[test]
fn t12_13_state_table_lamp_direct() {
    use Lamp::{Blue, Gray, Green, Red, Yellow};
    use SubState::*;
    let table = [
        (Checking, Gray, false),
        (NotInstalled, Gray, false),
        (LoginNeeded, Gray, false),
        (LoggingIn, Blue, false),
        (Connected, Green, true),
        (NotSubscription, Yellow, true),
        (CheckFailed, Red, false),
        (FreeBlocked, Red, false),
        (Disabled, Gray, false),
    ];
    for (s, lamp, direct) in table {
        assert_eq!((s.lamp(), s.direct()), (lamp, direct), "{s:?}");
    }
}

#[test]
fn t12_13_backend_derives_all_nine_states() {
    use SubState::*;
    let mut checking = given();
    checking.rows = None;
    let checking = checking.board();
    let want = [("claude", Checking), ("codex", Checking), ("agy", Checking)];
    assert_eq!(checking.subs, want);
    let mut g = given()
        .row("claude", true, LoggedIn, Free)
        .row("codex", true, Expired, Paid)
        .row("agy", false, LoggedOut, Unknown);
    assert_eq!(state(&g.board(), "claude"), FreeBlocked);
    assert_eq!(state(&g.board(), "codex"), LoginNeeded);
    assert_eq!(state(&g.board(), "agy"), NotInstalled);
    g = (g.row("claude", true, Login::CheckFailed, Unknown)).row("agy", true, LoggedOut, Unknown);
    g.logging_in = Some("codex");
    let b = g.board();
    let want = [CheckFailed, LoggingIn, LoginNeeded];
    assert_eq!(b.subs.iter().map(|e| e.1).collect::<Vec<_>>(), want);
    let mut g = given().row("claude", true, LoggedIn, Free);
    (g.non_sub, g.disabled, g.logging_in) = (vec!["codex"], vec!["agy"], Some("agy"));
    let b = g.board();
    assert_eq!(state(&b, "codex"), NotSubscription);
    assert_eq!(state(&b, "agy"), Disabled, "disabled wins over logging in");
    assert_eq!(state(&b, "claude"), FreeBlocked, "free plan: claude only");
    let b = given().row("codex", true, LoggedIn, Free).board();
    assert_eq!(state(&b, "codex"), Connected);
    for login in [LoggedIn, Expired, Login::CheckFailed] {
        let b = given().row("claude", false, login, Free).board();
        assert_eq!(state(&b, "claude"), NotInstalled, "{login:?}");
    }
}

#[test]
fn t12_13_badge_three_lamps_in_priority_order() {
    let mut g = given().row("codex", true, CheckFailed, Unknown);
    g.non_sub = vec!["agy"];
    let (badge, lamps) = g.board().badge();
    assert_eq!(badge, Badge::Conn);
    use Lamp::{Blue, Green, Red, Yellow};
    assert_eq!(lamps, [Green, Red, Yellow]);
    (g.order, g.logging_in) = (vec!["agy", "codex", "claude"], Some("codex"));
    let (badge, lamps) = g.board().badge();
    assert_eq!(badge, Badge::Conn);
    assert_eq!(lamps, [Yellow, Blue, Green]);
}

/// 앞 순위 행이 아직 없어도 배지는 첫 확인을 마쳤으니 `conn`(F22, T22.6).
#[test]
fn t12_13_missing_row_still_badges_conn() {
    let mut g = given();
    g.rows.as_mut().expect("rows").retain(|r| r.id != "claude");
    let b = g.board();
    assert_eq!(state(&b, "codex"), SubState::Connected);
    assert_eq!(b.badge().0, Badge::Conn);
}

/// 구독이 모두 안 돼도 키가 있으면 배지는 `conn`(F22), 키는 표 순서.
#[test]
fn keys_only_badge_conn_in_table_order() {
    let mut g = given()
        .row("claude", true, LoggedOut, Unknown)
        .row("codex", false, LoggedOut, Unknown)
        .row("agy", true, Expired, Paid);
    g.keys = ALL_KEYS.to_vec();
    let b = g.board();
    assert_eq!(b.badge().0, Badge::Conn);
    assert_eq!(b.keys, ALL_KEYS);
}

/// T22.6: 배지 state = 첫 확인 전 `checking` · 직접 쓸 수 있는 연결 0 `none` · 그 밖 `conn`.
/// 기본 AI 는 보지 않는다(기본 AI 가 못 쓰는 연결이어도 다른 direct 가 있으면 `conn`).
#[test]
fn t22_6_badge_state_table() {
    let none_usable = || {
        (given().row("claude", false, LoggedOut, Unknown))
            .row("codex", false, LoggedOut, Unknown)
            .row("agy", false, LoggedOut, Unknown)
    };
    let mut before = given();
    (before.rows, before.keys) = (None, ALL_KEYS.to_vec());
    let mut one_key = none_usable();
    one_key.keys = vec![("openrouter", Readable), ("anthropic", Locked)];
    let mut locked_only = none_usable();
    locked_only.keys = vec![("anthropic", Locked), ("openai", KeyState::Missing)];
    let mut non_sub = none_usable().row("agy", true, LoggedIn, Paid);
    non_sub.non_sub = vec!["agy"];
    let mut disabled = given();
    disabled.disabled = vec!["claude", "codex", "agy"];
    let cases = [
        ("rows None", before, Badge::Checking),
        ("all not installed, no keys", none_usable(), Badge::None),
        ("only locked or missing keys", locked_only, Badge::None),
        ("all subs disabled", disabled, Badge::None),
        (
            "one sub direct",
            none_usable().row("codex", true, LoggedIn, Paid),
            Badge::Conn,
        ),
        ("non-subscription login is direct", non_sub, Badge::Conn),
        ("one key readable", one_key, Badge::Conn),
        (
            "default claude unusable, codex direct",
            given().row("claude", true, Expired, Paid),
            Badge::Conn,
        ),
    ];
    for (name, g, want) in cases {
        assert_eq!(g.board().badge().0, want, "{name}");
    }
}

/// 구독이 아닌 방식으로 로그인한 카드는 직접 고를 수 있다.
#[test]
fn t12_22_not_subscription_login_is_direct() {
    let mut g = given();
    g.non_sub = vec!["claude", "codex"];
    let b = g.board();
    assert_eq!(state(&b, "claude"), SubState::NotSubscription);
    assert!(state(&b, "claude").direct());
}

/// D3: 다음 연결됨 구독 → 구독이 아닌 방식 → Anthropic→OpenAI→Google → OpenRouter → 없음.
#[test]
fn t12_21_t12_22_retry_target_order_and_none() {
    let mut g = given().row("codex", true, LoggedIn, Paid);
    g.non_sub = vec!["codex"];
    g.keys = ALL_KEYS.to_vec();
    assert_eq!(g.board().retry_target("claude"), Some("agy"));
    assert_eq!(g.board().retry_target("agy"), Some("claude"));
    assert_eq!(g.board().retry_target("anthropic"), Some("claude"));
    g = g.row("agy", false, LoggedOut, Unknown);
    assert_eq!(g.board().retry_target("claude"), Some("codex"));
    g.non_sub.clear();
    g = (g.row("codex", true, LoggedOut, Unknown)).row("claude", true, Expired, Paid);
    let steps = [
        ("claude", Some("anthropic")),
        ("anthropic", Some("openai")),
        ("openai", Some("anthropic")),
    ];
    for (current, want) in steps {
        assert_eq!(g.board().retry_target(current), want, "{current}");
    }
    g.keys = vec![("google", Readable), ("openrouter", Readable)];
    assert_eq!(g.board().retry_target("claude"), Some("google"));
    assert_eq!(g.board().retry_target("google"), Some("openrouter"));
    g.keys = vec![("openrouter", Readable)];
    assert_eq!(g.board().retry_target("openrouter"), None);
    g.keys.clear();
    assert_eq!(g.board().retry_target("claude"), None);
}

/// 키링 잠김: 키·OpenRouter 는 못 씀. CLI 구독은 그대로.
#[test]
fn t12_16_locked_keyring() {
    let mut g = given()
        .row("claude", true, LoggedOut, Unknown)
        .row("codex", false, LoggedOut, Unknown)
        .row("agy", false, LoggedOut, Unknown);
    let ids = ["anthropic", "openai", "google", "openrouter"];
    g.keys = ids.iter().map(|id| (*id, Locked)).collect();
    let b = g.board();
    assert!(b.locked);
    assert!(b.keys.iter().all(|(_, k)| *k == Locked));
    assert_eq!(b.retry_target("claude"), None);
    assert!(!given().board().locked);
}
