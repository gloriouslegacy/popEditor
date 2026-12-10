// jobs select 테스트: 연결 결정(T5.7·T5.11·T12.1)·다른 제공자 재시도 대상(T6.4·T6.5, D3).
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
    let order = ["claude", "chatgpt", "codex", "agy"].map(String::from);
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

/// 직접 고른 `id` 가 `E_PROVIDER_UNUSABLE: <name>를 사용할 수 없습니다: <status>` 로 거부된다.
fn assert_refused(board: &Board, id: &str, name: &str, status: &str) {
    let err = p(board).resolve(id).expect_err(id).app_error();
    let want = format!("E_PROVIDER_UNUSABLE: {name}를 사용할 수 없습니다: {status}");
    assert_eq!(err.to_string(), want);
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

#[test]
fn t5_7_no_usable_subscription_is_no_provider() {
    let rows = [
        row("claude", true, Expired),
        row("codex", false, LoggedOut),
        row("agy", true, CheckFailed),
    ];
    assert_eq!(p(&board_of(&rows, &[])).resolve(AUTO), NO_PROVIDER);
    let none = Refused::NoProvider(NoProvider).app_error();
    assert_eq!(none, AppError::new(ErrorCode::NoProvider, &[]));
}

/// 자동 = 구독만. 키·OpenRouter 는 키가 있어도 직접 고를 때만 쓴다. 구독이 아닌 방식은 자동에서 빠진다(D4).
#[test]
fn t12_1_auto_is_subscription_only() {
    let keys = [("anthropic", Readable), ("openrouter", Readable)];
    let rows = [row("claude", true, Expired), row("codex", true, LoggedOut)];
    let keyed = board_of(&rows, &keys);
    assert_eq!(p(&keyed).resolve(AUTO), NO_PROVIDER);
    assert_eq!(p(&keyed).resolve("anthropic"), Ok("anthropic"));
    assert_eq!(p(&keyed).resolve("openrouter"), Ok("openrouter"));
    let rows = [row("claude", true, LoggedIn), row("codex", true, LoggedIn)];
    assert_eq!(p(&board_of(&rows, &keys)).resolve(AUTO), Ok("claude"));
    let non_sub = board_with(&rows, &keys, &["claude"], None, &[]);
    assert_eq!(p(&non_sub).resolve(AUTO), Ok("codex"));
    assert_eq!(p(&non_sub).resolve("claude"), Ok("claude"));
}

/// 다른 연결(agy)을 쓸 수 있어도 직접 고른 구독만 보고 카드 상태 글자를 알린다. 자동은 agy 로 간다.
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
    let (fail, login) = ("연결을 확인하지 못했습니다", "로그인 필요");
    let table = [
        (with(claude(false, LoggedOut)), "설치되지 않음"),
        (with(claude(true, Expired)), login),
        (with(claude(true, LoggedOut)), login),
        (with(claude(true, CheckFailed)), fail),
        (with(free), "무료 계정 사용 불가"),
        (logging_in, "로그인하는 중…"),
        (disabled, "이 앱에서 쓰지 않음"),
    ];
    for (board, status) in table {
        assert_refused(&board, "claude", "Claude", status);
        assert_eq!(p(&board).resolve(AUTO), Ok("agy"), "{status}");
    }
    // 앞 순위 Claude 가 확인 중이면 자동도 정하지 않는다.
    let checking = board_of(&others, &[]);
    assert_refused(&checking, "claude", "Claude", "확인 중…");
    assert_eq!(p(&checking).resolve(AUTO), NO_PROVIDER);
    for key in [Missing, Locked] {
        let board = board_of(&others, &[("chatgpt", key)]);
        assert_refused(&board, "chatgpt", "ChatGPT", "아직 지원하지 않음");
    }
}

#[test]
fn t5_11_named_key_connection_needs_readable_key() {
    let rows = [row("claude", true, LoggedIn)];
    let board = board_of(&rows, &[("anthropic", Readable), ("openai", Locked)]);
    assert_eq!(p(&board).resolve("anthropic"), Ok("anthropic"));
    for (key, status) in [(Missing, "API 키 없음"), (Locked, "API 키 잠김")] {
        let board = board_of(&rows, &[("anthropic", key)]);
        assert_refused(&board, "anthropic", "Anthropic", status);
    }
    assert_refused(&board, "openai", "OpenAI", "API 키 잠김");
    let openai = board_of(&rows, &[("openai", Readable)]);
    assert_eq!(p(&openai).resolve("openai"), Ok("openai"));
    let google = board_of(&rows, &[("google", Readable)]);
    assert_eq!(p(&google).resolve("google"), Ok("google"));
    assert_refused(&board, "google", "Google", "API 키 없음");
    let openrouter = board_of(&rows, &[("openrouter", Readable)]);
    assert_eq!(p(&openrouter).resolve("openrouter"), Ok("openrouter"));
    assert_refused(&board, "openrouter", "OpenRouter", "API 키 없음");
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

#[test]
fn auto_skips_http_connection_without_runner() {
    let rows = [row("claude", true, Expired), row("codex", true, LoggedIn)];
    let board = board_of(&rows, &[("chatgpt", Readable)]);
    assert_eq!(board.auto, Some("chatgpt"));
    assert_eq!(p(&board).resolve(AUTO), Ok("codex"));
}

#[test]
fn named_http_connection_without_runner_is_unusable() {
    let board = board_of(&[row("claude", true, LoggedIn)], &[("chatgpt", Readable)]);
    let (id, status) = ("chatgpt", "L_AI_STATUS_NOT_SUPPORTED_YET");
    assert_eq!(p(&board).resolve(id), Err(Refused::Unusable { id, status }));
}

#[test]
fn retry_other_skips_http_connection_without_runner() {
    let keys = [("chatgpt", Readable)];
    let board = board_of(&[row("claude", true, LoggedIn)], &keys);
    assert_eq!(p(&board).retry_other("claude"), None);
    let rows = [row("claude", true, LoggedIn), row("agy", true, LoggedIn)];
    let board = board_of(&rows, &keys);
    assert_eq!(p(&board).retry_other("claude"), Some("agy"));
}
