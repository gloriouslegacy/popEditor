// jobs select 테스트: 연결 결정(T5.11·T22.3)·다른 제공자 재시도 대상(T6.4·T6.5, D3).
use std::collections::BTreeMap;

use super::*;
use crate::ai::{board, Inputs, Login, Plan, StatusRow};
use KeyState::{Locked, Missing, Readable};
use Login::{CheckFailed, Expired, LoggedIn, LoggedOut};

const NO_PROVIDER: Result<&str, Refused> = Err(Refused::NoProvider(NoProvider));

fn row(id: &'static str, installed: bool, login: Login) -> StatusRow {
    StatusRow {
        id,
        installed,
        login,
        plan: Plan::Paid,
        image_input: id != "agy",
    }
}

/// lifecycle 과 같은 모양의 Board(우선순위 = 구독 기본 순서). `keys` 에 없는 키링 항목은 없음.
fn board_with(
    rows: &[StatusRow],
    keys: &[(&str, KeyState)],
    non_sub: &[&str],
    logging_in: Option<&str>,
    disabled: &[&str],
) -> Board {
    let keys: BTreeMap<_, _> = keys.iter().map(|(id, k)| (id.to_string(), *k)).collect();
    let disabled: Vec<String> = disabled.iter().map(|s| s.to_string()).collect();
    let order = ["claude", "codex", "agy"].map(String::from);
    board(&Inputs {
        rows: Some(rows),
        keys: &keys,
        non_sub,
        logging_in,
        disabled: &disabled,
        order: &order,
    })
}

fn board_of(rows: &[StatusRow], keys: &[(&str, KeyState)]) -> Board {
    board_with(rows, keys, &[], None, &[])
}

fn p(board: &Board) -> Providers<'_> {
    Providers { board }
}

/// 직접 고른 `id` 가 E_PROVIDER_UNUSABLE{provider: `L_CONN_<ID>`, status: 상태 키}로 거부된다.
/// T14.5: params 는 문구 키뿐이라 한글이 없다.
fn assert_refused(board: &Board, id: &str, status: &str) {
    let err = p(board).resolve(id).expect_err(id).app_error();
    let provider = format!("L_CONN_{}", id.to_uppercase());
    let params = [("provider", provider.as_str()), ("status", status)];
    assert_eq!(err, AppError::new(ErrorCode::ProviderUnusable, &params));
    let json = serde_json::to_value(&err).unwrap();
    let mut values = json["params"].as_object().unwrap().values();
    assert!(values.all(|v| v.as_str().unwrap().is_ascii()), "{json}");
}

/// spec F6 예시: Claude 로그인 만료 · Codex 한도 소진(현재, 로그인 됨) · Antigravity 로그인됨.
fn f6_example() -> Board {
    let rows = [
        row("claude", true, Expired),
        row("codex", true, LoggedIn),
        row("agy", true, LoggedIn),
    ];
    board_of(&rows, &[])
}

/// T22.3(경계, T5.7 대체): 자동 선택은 없다. 모든 연결을 쓸 수 있어도 `"auto"`·빈 값은 E_NO_PROVIDER(params 없음).
#[test]
fn t22_3_auto_and_empty_are_no_provider() {
    let keys = [("anthropic", Readable), ("openrouter", Readable)];
    let rows = [row("claude", true, LoggedIn), row("codex", true, LoggedIn)];
    let board = board_of(&rows, &keys);
    for requested in ["auto", ""] {
        assert_eq!(p(&board).resolve(requested), NO_PROVIDER, "{requested:?}");
    }
    let none = Refused::NoProvider(NoProvider).app_error();
    assert_eq!(none, AppError::new(ErrorCode::NoProvider, &[]));
}

/// T22.3(경계, T12.1 대체): 고른 연결을 그대로 실행 대상으로 한다 — 구독이 아닌 방식·키·OpenRouter 도.
/// 고른 연결을 못 쓰면 쓸 수 있는 다른 연결이 있어도 바꾸지 않고 E_PROVIDER_UNUSABLE.
#[test]
fn t22_3_named_connection_runs_as_is_and_unusable_is_not_switched() {
    let keys = [("anthropic", Readable), ("openrouter", Readable)];
    let rows = [row("claude", true, LoggedIn), row("codex", true, LoggedIn)];
    let non_sub = board_with(&rows, &keys, &["claude"], None, &[]);
    for id in ["claude", "codex", "anthropic", "openrouter"] {
        assert_eq!(p(&non_sub).resolve(id), Ok(id));
    }
    let rows = [row("claude", true, Expired), row("codex", true, LoggedIn)];
    let board = board_of(&rows, &keys);
    assert_refused(&board, "claude", "L_SUB_LOGIN_NEEDED");
    assert_refused(&board, "openai", "L_AI_STATUS_KEY_MISSING");
}

/// 다른 연결(agy)을 쓸 수 있어도 직접 고른 구독만 보고 카드 상태 글자를 알린다.
#[test]
fn t5_11_named_unusable_subscription_shows_card_status() {
    let (codex, agy) = (row("codex", false, LoggedOut), row("agy", true, LoggedIn));
    let others = [codex.clone(), agy.clone()];
    let claude = |installed, login| row("claude", installed, login);
    let free = StatusRow {
        plan: Plan::Free,
        ..claude(true, LoggedIn)
    };
    let with = |c: StatusRow| board_of(&[c, codex.clone(), agy.clone()], &[]);
    let rows = [claude(true, LoggedIn), codex.clone(), agy.clone()];
    let logging_in = board_with(&rows, &[], &[], Some("claude"), &[]);
    let disabled = board_with(&rows, &[], &[], None, &["claude"]);
    let login = "L_SUB_LOGIN_NEEDED";
    let table = [
        (with(claude(false, LoggedOut)), "L_SUB_NOT_INSTALLED"),
        (with(claude(true, Expired)), login),
        (with(claude(true, LoggedOut)), login),
        (with(claude(true, CheckFailed)), "L_SUB_CHECK_FAILED"),
        (with(free), "L_SUB_FREE_BLOCKED"),
        (logging_in, "L_SUB_LOGGING_IN"),
        (disabled, "L_SUB_DISABLED"),
    ];
    for (board, status) in table {
        assert_refused(&board, "claude", status);
        assert_eq!(p(&board).resolve("agy"), Ok("agy"), "{status}");
    }
    let checking = board_of(&others, &[]);
    assert_refused(&checking, "claude", "L_SUB_CHECKING");
    assert_refused(&checking, "codex", "L_SUB_NOT_INSTALLED");
}

#[test]
fn t5_11_named_key_connection_needs_readable_key() {
    let rows = [row("claude", true, LoggedIn)];
    let board = board_of(&rows, &[("anthropic", Readable), ("openai", Locked)]);
    assert_eq!(p(&board).resolve("anthropic"), Ok("anthropic"));
    let (missing, locked) = ("L_AI_STATUS_KEY_MISSING", "L_AI_STATUS_KEY_LOCKED");
    for (key, status) in [(Missing, missing), (Locked, locked)] {
        let board = board_of(&rows, &[("anthropic", key)]);
        assert_refused(&board, "anthropic", status);
    }
    assert_refused(&board, "openai", locked);
    let openai = board_of(&rows, &[("openai", Readable)]);
    assert_eq!(p(&openai).resolve("openai"), Ok("openai"));
    let google = board_of(&rows, &[("google", Readable)]);
    assert_eq!(p(&google).resolve("google"), Ok("google"));
    assert_refused(&board, "google", missing);
    let openrouter = board_of(&rows, &[("openrouter", Readable)]);
    assert_eq!(p(&openrouter).resolve("openrouter"), Ok("openrouter"));
    assert_refused(&board, "openrouter", missing);
}

#[test]
fn named_unknown_connection_is_no_provider() {
    let board = f6_example();
    assert_eq!(p(&board).resolve("unknown"), NO_PROVIDER);
    assert_eq!(p(&board).resolve(""), NO_PROVIDER);
    assert_eq!(p(&board).resolve("agy"), Ok("agy"));
}

#[test]
fn t6_4_retry_other_follows_d3_order() {
    let board = f6_example();
    assert_eq!(p(&board).retry_other("codex"), Some("agy"));
    assert_eq!(p(&board).retry_other("agy"), Some("codex"));
    // 연결됨 구독 → 구독이 아닌 방식 → 키 연결(Anthropic → OpenAI 순, 실행기 있는 것만).
    let rows = [row("claude", true, LoggedIn), row("codex", true, LoggedIn)];
    let keys = [("openai", Readable), ("anthropic", Readable)];
    let board = board_of(&rows, &keys);
    assert_eq!(p(&board).retry_other("claude"), Some("codex"));
    let board = board_with(&rows, &keys, &["claude", "codex"], None, &[]);
    assert_eq!(p(&board).retry_other("codex"), Some("claude"));
    let board = board_of(&[row("claude", true, LoggedIn)], &keys);
    assert_eq!(p(&board).retry_other("claude"), Some("anthropic"));
    assert_eq!(p(&board).retry_other("anthropic"), Some("claude"));
    let board = board_of(&[], &keys);
    assert_eq!(p(&board).retry_other("anthropic"), Some("openai"));
    assert_eq!(p(&board).retry_other("openai"), Some("anthropic"));
    let board = board_of(&[], &[("anthropic", Readable)]);
    assert_eq!(p(&board).retry_other("anthropic"), None);
    // 키 연결 다음이 OpenRouter.
    let board = board_of(&[], &[("openrouter", Readable), ("anthropic", Readable)]);
    assert_eq!(p(&board).retry_other("anthropic"), Some("openrouter"));
}

#[test]
fn t6_5_no_other_usable_hides_button() {
    let rows = [
        row("claude", true, Expired),
        row("codex", true, LoggedIn),
        row("agy", false, LoggedOut),
    ];
    assert_eq!(p(&board_of(&rows, &[])).retry_other("codex"), None);
}
