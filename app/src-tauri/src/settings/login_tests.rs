// settings 로그아웃·링크 명령 테스트(commands_tests.rs 의 하위 모듈). 실제 CLI·브라우저는 띄우지 않는다.
// T12.15 로그아웃 실행·재확인 / `settings_open_link` 대상 검사.
use super::super::login_commands::{logout, open_link};
use super::super::login_session::Logins;
use super::*;
use std::cell::{Cell, RefCell};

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
    let run = |id: &str| cache.sign_out(id, Ok(()));
    let ov = logout(&ctx, &Logins::default(), "claude", run).expect("logged out");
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
    let run = |id: &str| cache.sign_out(id, Err(failed.clone()));
    let result = logout(&ctx, &Logins::default(), "claude", run);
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
        "openrouter",
        "agy",
        "anthropic",
        "",
        "Claude",
        "codex ",
    ] {
        let run = |id: &str| cache.sign_out(id, Ok(()));
        let result = logout(&ctx, &Logins::default(), id, run);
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
    open_link(&logins, "usage", open).expect("usage");
    open_link(&logins, "install:claude", open).expect("install");
    for target in [
        "",
        "login:claude",
        "login:openrouter",
        "install:codex",
        "https://chatgpt.com/settings/usage",
    ] {
        let want = format_error("target", "usage");
        assert_eq!(open_link(&logins, target, open), Err(want), "{target:?}");
    }
    assert_eq!(
        *opened.borrow(),
        [
            "https://chatgpt.com/settings/usage",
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
