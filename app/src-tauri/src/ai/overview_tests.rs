// ai overview 테스트(overview.rs 의 `mod tests`): 단계 5 3제공자 판정(F2) + 연결 8종 상태·자동·재시도(F12).
use super::*;
use KeyState::{Locked, Missing, Readable};
use Login::{CheckFailed, Expired, LoggedIn, LoggedOut};
use Plan::{Free, Paid, Unknown};

const ORDER: [&str; 3] = ["claude", "codex", "agy"];
const PRIO: [&str; 4] = ["claude", "chatgpt", "codex", "agy"];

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
        order: PRIO.to_vec(),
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
fn t12_13_state_table_lamp_auto_direct() {
    use Lamp::{Blue, Gray, Green, Red, Yellow};
    use SubState::*;
    let table = [
        (Checking, Gray, false, false),
        (NotInstalled, Gray, false, false),
        (LoginNeeded, Gray, false, false),
        (LoggingIn, Blue, false, false),
        (Connected, Green, true, true),
        (NotSubscription, Yellow, false, true),
        (CheckFailed, Red, false, false),
        (FreeBlocked, Red, false, false),
        (Disabled, Gray, false, false),
    ];
    for (s, lamp, auto, direct) in table {
        let got = (s.lamp(), s.auto(), s.direct());
        assert_eq!(got, (lamp, auto, direct), "{s:?}");
    }
}

#[test]
fn t12_13_backend_derives_all_nine_states() {
    use SubState::*;
    let mut checking = given();
    checking.rows = None;
    let checking = checking.board();
    let want = [
        ("claude", Checking),
        ("chatgpt", LoginNeeded),
        ("codex", Checking),
        ("agy", Checking),
    ];
    assert_eq!(checking.subs, want);
    let mut g = given()
        .row("claude", true, LoggedIn, Free)
        .row("codex", true, Expired, Paid)
        .row("agy", false, LoggedOut, Unknown);
    assert_eq!(state(&g.board(), "claude"), FreeBlocked);
    assert_eq!(state(&g.board(), "codex"), LoginNeeded);
    assert_eq!(state(&g.board(), "agy"), NotInstalled);
    g = (g.row("claude", true, Login::CheckFailed, Unknown)).row("agy", true, LoggedOut, Unknown);
    g.keys = vec![("chatgpt", Readable)];
    g.logging_in = Some("codex");
    let b = g.board();
    let want = [CheckFailed, Connected, LoggingIn, LoginNeeded];
    assert_eq!(b.subs.iter().map(|e| e.1).collect::<Vec<_>>(), want);
    let mut g = given().row("claude", true, LoggedIn, Free);
    (g.non_sub, g.disabled, g.logging_in) = (vec!["codex"], vec!["agy"], Some("agy"));
    let b = g.board();
    assert_eq!(state(&b, "codex"), NotSubscription);
    assert_eq!(state(&b, "agy"), Disabled, "disabled wins over logging in");
    assert_eq!(state(&b, "claude"), FreeBlocked, "free plan: claude only");
    let b = given().row("codex", true, LoggedIn, Free).board();
    assert_eq!(state(&b, "codex"), Connected);
}

#[test]
fn t12_13_badge_four_lamps_in_priority_order() {
    let mut g = given().row("codex", true, CheckFailed, Unknown);
    (g.non_sub, g.logging_in) = (vec!["agy"], Some("chatgpt"));
    let (badge, lamps) = g.board().badge();
    assert_eq!(badge, Badge::Provider("claude"));
    use Lamp::{Blue, Green, Red, Yellow};
    assert_eq!(lamps, [Green, Blue, Red, Yellow]);
    g.order = vec!["agy", "codex", "chatgpt", "claude"];
    let (badge, lamps) = g.board().badge();
    assert_eq!(badge, Badge::Provider("claude"));
    assert_eq!(lamps, [Yellow, Red, Blue, Green]);
}

/// 앞 순위가 확인 중이면 자동 대상을 정하지 않고 배지 `확인 중`(깜빡임 방지), 확정되면 그때 자동 대상.
#[test]
fn t12_13_checking_ahead_holds_auto() {
    let mut g = given();
    (g.rows, g.keys) = (None, vec![("chatgpt", Readable)]);
    let b = g.board();
    assert_eq!((b.auto, b.badge().0), (None, Badge::Checking));
    g.rows = given().rows;
    let b = g.board();
    assert_eq!(b.auto, Some("claude"));
    assert_eq!(b.badge().0, Badge::Provider("claude"));
    g = g.row("claude", true, LoggedOut, Unknown);
    assert_eq!(g.board().auto, Some("chatgpt"));
}

/// 명세 예시: Claude 연결됨·ChatGPT 로그인 필요·Anthropic 키 있음 → 자동 Claude. 구독이 모두 안 되면 키가 있어도 없음.
#[test]
fn t12_1_auto_is_subscription_only() {
    let mut g = given()
        .row("codex", false, LoggedOut, Unknown)
        .row("agy", true, Expired, Paid);
    g.keys = vec![("anthropic", Readable)];
    assert_eq!(g.board().auto, Some("claude"));
    g = g.row("claude", true, LoggedOut, Unknown);
    g.keys = ALL_KEYS.to_vec();
    let b = g.board();
    assert_eq!((b.auto, b.badge().0), (None, Badge::None));
    assert_eq!(b.keys, ALL_KEYS);
    let mut g = given();
    g.order = vec!["codex", "agy", "claude", "chatgpt"];
    assert_eq!(g.board().auto, Some("codex"));
    g.disabled = vec!["codex"];
    assert_eq!(g.board().auto, Some("agy"), "disabled is skipped");
}

/// D4: 구독이 아닌 방식으로 로그인한 카드는 자동에서 빠지고 직접 고를 수만 있다.
#[test]
fn t12_22_not_subscription_login_is_direct_only() {
    let mut g = given();
    g.non_sub = vec!["claude", "codex"];
    let b = g.board();
    assert_eq!(state(&b, "claude"), SubState::NotSubscription);
    assert!(state(&b, "claude").direct());
    assert_eq!(b.auto, Some("agy"));
    g.non_sub.push("agy");
    assert_eq!(g.board().auto, None);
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

/// 키링 잠김: ChatGPT 카드 `확인 못 함`(빨강·잠금 풀기), 키·OpenRouter 는 못 씀. CLI 구독은 그대로.
#[test]
fn t12_16_locked_keyring() {
    let mut g = given()
        .row("claude", true, LoggedOut, Unknown)
        .row("codex", false, LoggedOut, Unknown)
        .row("agy", false, LoggedOut, Unknown);
    let ids = ["chatgpt", "anthropic", "openai", "google", "openrouter"];
    g.keys = ids.iter().map(|id| (*id, Locked)).collect();
    let b = g.board();
    assert_eq!(state(&b, "chatgpt"), SubState::CheckFailed);
    assert_eq!(SubState::CheckFailed.lamp(), Lamp::Red);
    assert!(b.locked);
    assert!(b.keys.iter().all(|(_, k)| *k == Locked));
    assert_eq!((b.auto, b.retry_target("claude")), (None, None));
    let b = given().board();
    assert!(!b.locked);
    g = g.row("claude", true, LoggedIn, Paid);
    assert_eq!(g.board().auto, Some("claude"));
}
