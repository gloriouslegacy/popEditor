// settings 로그아웃·링크 명령 테스트(commands_tests.rs 의 하위 모듈). 실제 CLI·브라우저는 띄우지 않는다.
// T12.15 로그아웃 실행·재확인 / `settings_open_link` 대상 검사 / OpenRouter 로그인·연결 해제(spec F12, 가짜 로그인만).
use super::super::login_commands::{logout, open_link, open_login, start_openrouter};
use super::super::login_session::{cancel, start, Turn};
use super::login_session::{busy, events, free, kinds};
use super::*;
use crate::ai::auth::cli_login::Event;
use crate::ai::usage::Failure;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::Duration;

/// 로그인된 claude 가 캐시에 있는 상태. 로그아웃하면 `signed_in` 이 꺼지고, 캐시는 `refresh_now` 로만 따라온다.
pub(super) struct SignedIn {
    pub(super) signed_in: Cell<bool>,
    cached: RefCell<Vec<StatusRow>>,
    pub(super) calls: RefCell<Vec<String>>,
}

impl SignedIn {
    pub(super) fn new() -> Self {
        Self {
            signed_in: Cell::new(true),
            cached: RefCell::new(vec![claude(Login::LoggedIn)]),
            calls: RefCell::default(),
        }
    }

    /// 가짜 CLI 로그아웃: 로그인은 풀리고 결과는 `result`.
    fn sign_out(&self, id: &str, result: Result<(), AppError>) -> Result<(), AppError> {
        self.calls.borrow_mut().push(format!("logout {id}"));
        self.signed_in.set(false);
        result
    }
}

impl Status for SignedIn {
    fn snapshot(&self) -> Option<Vec<StatusRow>> {
        Some(self.cached.borrow().clone())
    }

    fn refresh(&self) -> Vec<StatusRow> {
        panic!("login and logout must not use the cached recheck");
    }

    fn refresh_now(&self) -> Vec<StatusRow> {
        self.calls.borrow_mut().push("recheck".to_owned());
        let login = match self.signed_in.get() {
            true => Login::LoggedIn,
            false => Login::LoggedOut,
        };
        self.cached.replace(vec![claude(login)]);
        self.cached.borrow().clone()
    }
}

fn claude(login: Login) -> StatusRow {
    StatusRow {
        id: "claude",
        installed: true,
        login,
        plan: Plan::Paid,
        image_input: true,
    }
}

pub(super) fn claude_state(ov: &AiOverview) -> Option<&'static str> {
    let conns = &ov.board.conns;
    conns.iter().find(|r| r.id == "claude").expect("row").state
}

/// T12.15: 로그아웃 → 재확인 순서로 한 번씩, 응답은 재확인한 상태.
#[test]
fn t12_15_logout_returns_rechecked_state() {
    let f = Fixture::new("login-t12-15");
    let cache = SignedIn::new();
    let ctx = Ctx {
        cache: &cache,
        ..f.ctx()
    };
    assert_eq!(claude_state(&get(&ctx).expect("before")), Some("connected"));
    let run = |id: &str, _| cache.sign_out(id, Ok(()));
    let ov = logout(&ctx, "claude", run).expect("logged out");
    assert_eq!(claude_state(&ov), Some("loginNeeded"));
    assert_eq!(*cache.calls.borrow(), ["logout claude", "recheck"]);
}

/// T12.15: 실패(예: 풀린 뒤 마감 초과)해도 재확인하고, 반환은 로그아웃 오류 그대로.
#[test]
fn t12_15_failed_logout_rechecks_and_keeps_error() {
    let f = Fixture::new("login-t12-15-fail");
    let cache = SignedIn::new();
    let ctx = Ctx {
        cache: &cache,
        ..f.ctx()
    };
    let params = [("provider", "Claude"), ("card", "L_AI_LOGOUT_FAILED")];
    let failed = AppError::new(ErrorCode::Login, &params);
    let run = |id: &str, _| cache.sign_out(id, Err(failed.clone()));
    let result = logout(&ctx, "claude", run);
    assert_eq!(result.err(), Some(failed));
    assert_eq!(*cache.calls.borrow(), ["logout claude", "recheck"]);
    let ov = get(&ctx).expect("after");
    assert_eq!(claude_state(&ov), Some("loginNeeded"));
}

#[test]
fn logout_rejects_other_connections_without_running() {
    let f = Fixture::new("login-reject");
    let cache = SignedIn::new();
    let ctx = Ctx {
        cache: &cache,
        ..f.ctx()
    };
    for id in [
        "chatgpt",
        "OpenRouter",
        "agy",
        "anthropic",
        "",
        "Claude",
        "codex ",
    ] {
        let run = |id: &str, _| cache.sign_out(id, Ok(()));
        let result = logout(&ctx, id, run);
        let want = format_error("provider", "claude");
        assert_eq!(result.err(), Some(want), "{id:?}");
    }
    assert!(cache.calls.borrow().is_empty());
}

#[test]
fn open_link_opens_only_fixed_targets() {
    let opened = RefCell::new(Vec::new());
    let open = |url: &str| {
        opened.borrow_mut().push(url.to_owned());
        Ok(())
    };
    let logins = Logins::default();
    open_link(&logins, "usage:anthropic", open).expect("usage");
    open_link(&logins, "install:claude", open).expect("install");
    for target in [
        "",
        "usage",
        "login:claude",
        "login:openrouter",
        "install:codex",
        "https://chatgpt.com/settings/usage",
    ] {
        let want = format_error("target", "usage:anthropic");
        assert_eq!(open_link(&logins, target, open), Err(want), "{target:?}");
    }
    assert_eq!(
        *opened.borrow(),
        [
            "https://platform.claude.com/usage",
            "https://code.claude.com/docs/en/setup"
        ]
    );
}

#[test]
fn open_link_failure_is_ipc_error_with_cause() {
    let fail = |_: &str| Err(std::io::Error::other("no opener"));
    let err = open_link(&Logins::default(), "source", fail).expect_err("failed");
    let want = AppError::new(ErrorCode::Ipc, &[("cmd", "settings_open_link")]);
    assert_eq!((&err, err.cause()), (&want, Some("no opener")));
}

const OR_KEY: &str = "popeditor-or-key-1234";

fn or_card(card: &str) -> AppError {
    AppError::new(
        ErrorCode::Login,
        &[("provider", "L_CONN_OPENROUTER"), ("card", card)],
    )
}

fn openrouter_direct(ov: &AiOverview) -> bool {
    let conns = &ov.board.conns;
    conns
        .iter()
        .find(|r| r.id == "openrouter")
        .expect("row")
        .direct
}

/// 401 로 쉬는 OpenRouter 사용량(조회 1번). 값을 버리면 다음 조회가 다시 돈다.
fn resting_usage(calls: &Arc<AtomicUsize>) -> UsageCache {
    let counted = Arc::clone(calls);
    let fetch = move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(Failure::Unauthorized)
    };
    let usage = UsageCache::fake_source("openrouter", fetch, chrono::Utc::now);
    usage.get("openrouter", false);
    usage.get("openrouter", false);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "rests after 401");
    usage
}

/// 가짜 로그인: 취소를 2초까지 기다린다.
fn until_cancelled(cancel: &AtomicBool) -> Result<Event, AppError> {
    let seen = (0..400).any(|_| {
        std::thread::sleep(Duration::from_millis(5));
        cancel.load(Ordering::Relaxed)
    });
    Ok(if seen {
        Event::Cancelled
    } else {
        Event::Expired
    })
}

/// 성공: CLI 재확인 없이 지금 캐시로 만든 화면 값이 `finished` 에 실리고, 사용량 값은 버려진다.
#[test]
fn openrouter_login_finishes_with_overview_and_drops_usage() {
    let calls = Arc::new(AtomicUsize::new(0));
    let usage = resting_usage(&calls);
    let (f, cache) = (Fixture::new("openrouter-login"), SignedIn::new());
    let ctx = Ctx {
        cache: &cache,
        usage: &usage,
        ..f.ctx()
    };
    assert!(!openrouter_direct(&get(&ctx).expect("before")));
    let saved = |cancel: &AtomicBool| {
        assert!(!cancel.load(Ordering::Relaxed));
        Ok(Event::Finished)
    };
    // 키 저장은 ai::auth::openrouter 몫이라 가짜 로그인이 끝나기 전에 심어 둔다.
    f.keys.plant("openrouter", OR_KEY);
    let got = events(
        &ctx,
        start_openrouter(&f.logins, saved).expect("started"),
        |_| {},
    );
    assert_eq!(kinds(&got), ["started", "finished"]);
    let after = get(&ctx).expect("after");
    assert_eq!(got[1]["overview"], json!(after));
    assert!(openrouter_direct(&after));
    assert!(cache.calls.borrow().is_empty(), "no CLI recheck");
    usage.get("openrouter", false);
    assert_eq!(calls.load(Ordering::SeqCst), 2, "usage dropped after login");
    assert!(free(&f.logins));
}

/// 로그인 오류(루프백 포트 실패·교환 거절 등, 카드 번역은 ai::auth::openrouter 테스트)는 code·params 그대로 `failed`.
#[test]
fn openrouter_login_errors_reach_the_card() {
    let f = Fixture::new("openrouter-login-fail");
    for card in ["L_AI_LOGIN_OPEN_FAILED", "L_AI_LOGIN_VERIFY_FAILED"] {
        let error = or_card(card).with_cause("loopback bind failed");
        let sent = error.clone();
        let session = start_openrouter(&f.logins, move |_| Err(sent)).expect("started");
        let got = events(&f.ctx(), session, |_| {});
        assert_eq!(kinds(&got), ["started", "failed"], "{card}");
        assert_eq!(got[1]["code"], "E_LOGIN", "{card}");
        assert_eq!(got[1]["params"], json!(error)["params"], "{card}");
        assert!(free(&f.logins));
    }
}

/// 취소 → 조용히 `cancelled`. 도는 로그인 없을 때의 취소는 다음 로그인에 남지 않는다.
#[test]
fn openrouter_login_cancel_ends_quietly() {
    let f = Fixture::new("openrouter-cancel");
    cancel(&f.logins, "openrouter").expect("nothing running");
    let session = start_openrouter(&f.logins, until_cancelled).expect("started");
    assert!(
        !f.logins.http_cancel().load(Ordering::Relaxed),
        "earlier cancel cleared"
    );
    let got = events(&f.ctx(), session, |e| {
        if e["type"] == "started" {
            cancel(&f.logins, "openrouter").expect("cancel");
        }
    });
    assert_eq!(
        got,
        [json!({"type": "started"}), json!({"type": "cancelled"})]
    );
    assert!(free(&f.logins));
}

/// 앱 전체 로그인 하나(V-7): 다른 일이 돌면 거부(로그인 함수가 돌지 않음), 도는 동안 CLI 로그인·연결 해제도 거부.
#[test]
fn openrouter_login_shares_the_single_login_slot() {
    let f = Fixture::new("openrouter-busy");
    let held = f
        .logins
        .begin(Turn::Logout, |_| Ok(()))
        .expect("logout running");
    let refused = start_openrouter(&f.logins, |_| panic!("login ran"));
    assert_eq!(refused.err(), Some(busy()));
    drop(held);
    f.keys.plant("openrouter", OR_KEY);
    let session = start_openrouter(&f.logins, until_cancelled).expect("started");
    let got = events(&f.ctx(), session, |e| {
        if e["type"] == "started" {
            let cli = start(&f.logins, "codex", |_, _, _| panic!("cli login ran"));
            assert_eq!(cli.err(), Some(busy()));
            let off = logout(&f.ctx(), "openrouter", |_, _| panic!("cli logout ran"));
            assert_eq!(off.err(), Some(busy()));
            cancel(&f.logins, "openrouter").expect("cancel");
        }
    });
    assert_eq!(kinds(&got), ["started", "cancelled"]);
    assert_eq!(f.keys.last4("openrouter"), Ok(Some("1234".to_owned())));
}

/// `연결 해제`: CLI 없이 키링 항목 삭제·사용량 값 버림, 화면 값은 재확인 없이 지금 캐시로.
#[test]
fn openrouter_disconnect_deletes_key_and_drops_usage() {
    let calls = Arc::new(AtomicUsize::new(0));
    let usage = resting_usage(&calls);
    let (f, cache) = (Fixture::new("openrouter-disconnect"), SignedIn::new());
    let ctx = Ctx {
        cache: &cache,
        usage: &usage,
        ..f.ctx()
    };
    f.keys.plant("openrouter", OR_KEY);
    assert!(openrouter_direct(&get(&ctx).expect("before")));
    let ov = logout(&ctx, "openrouter", |_, _| panic!("cli logout ran")).expect("disconnected");
    assert!(!openrouter_direct(&ov));
    assert_eq!(f.keys.last4("openrouter"), Ok(None));
    assert!(cache.calls.borrow().is_empty(), "no CLI recheck");
    usage.get("openrouter", false);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "usage dropped after disconnect"
    );
    assert!(free(&f.logins));
}

/// 인가 주소는 `links::resolve` 를 지난 것만 브라우저로 간다. 거부·열기 실패는 카드 OPEN_FAILED, 원인에 주소 없음.
#[test]
fn openrouter_login_url_opens_only_through_the_allow_list() {
    let opened = RefCell::new(Vec::new());
    let open = |url: &str| {
        opened.borrow_mut().push(url.to_owned());
        Ok(())
    };
    let want = or_card("L_AI_LOGIN_OPEN_FAILED");
    let good = "https://openrouter.ai/auth?callback_url=http%3A%2F%2Flocalhost%3A5000%2Fcallback";
    let long = format!("https://openrouter.ai/auth?state={}", "a".repeat(5000));
    for bad in [
        "https://evil.example/auth",
        "http://openrouter.ai/auth",
        "https://openrouter.ai.evil.example/auth",
        "https://user@openrouter.ai/auth",
        "https://openrouter.ai/auth?x=a b",
        long.as_str(),
    ] {
        let err = open_login(bad, open).expect_err("rejected");
        assert_eq!(err, want, "{bad}");
        assert!(
            !err.cause().expect("cause").contains("openrouter.ai/"),
            "{bad}"
        );
    }
    assert!(opened.borrow().is_empty(), "browser not opened");
    open_login(good, open).expect("opened");
    assert_eq!(*opened.borrow(), [good]);
    let fail = |url: &str| Err(std::io::Error::other(url.to_owned()));
    let err = open_login(good, fail).expect_err("open failed");
    assert_eq!(err, want);
    assert!(!err.cause().expect("cause").contains("openrouter.ai"));
}
