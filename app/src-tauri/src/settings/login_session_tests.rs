// settings 로그인 세션 명령 테스트(commands_tests.rs 의 하위 모듈). 실제 CLI·브라우저는 띄우지 않는다(가짜 CLI 는 Linux sh 만).
// T12.4(명령 경계) 취소·앱 종료 뒤 프로세스 0개·끝 이벤트마다 재확인·동시 하나 / 로그인 주소 링크·코드 전달.
use super::super::login_commands::{logout, open_link};
use super::super::login_session::{cancel, forward, send_code, start, LoginEvent, Started, Turn};
use super::login::{claude_state, SignedIn};
use super::*;
use crate::ai::auth::cli_login::{Event, Sessions};
use crate::platform;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::time::Duration;

const URL: &str = "https://claude.ai/oauth/authorize?code=true&state=s1";

/// 임시 폴더에 가짜 CLI 를 쓴다. 본문의 `@` 는 그 폴더. sh 를 못 쓰는 OS 면 None(Windows 미수행, 단계 7).
fn fake(f: &Fixture, body: &str) -> Option<PathBuf> {
    if !platform::fake_cli_supported() {
        return None;
    }
    let dir = f.dir.display().to_string();
    let cli = platform::write_fake_cli(&f.dir, "cli", &body.replace('@', &dir));
    // 방금 쓴 파일의 fd 가 다른 테스트 스레드의 fork 에 상속된 틈(ETXTBSY)을 기다린다(fake_cli::write 와 같은 한계).
    std::thread::sleep(Duration::from_millis(100));
    Some(cli)
}

/// 자기·손자 pid 를 적고 주소를 찍은 뒤 끝나지 않는다.
fn hanging() -> String {
    format!("echo $$ > @/a.pid\nsleep 600 &\necho $! > @/b.pid\necho '{URL}'\nwait")
}

/// `file` 에 적힌 pid 가 /proc 에 있고 좀비가 아닌지.
pub(super) fn alive(dir: &Path, file: &str) -> bool {
    let pid = std::fs::read_to_string(dir.join(file)).expect("pid file");
    std::fs::read_to_string(format!("/proc/{}/stat", pid.trim())).is_ok_and(|s| {
        !s.rsplit_once(") ")
            .is_some_and(|(_, st)| st.starts_with('Z'))
    })
}

/// 1초 안에 가짜 CLI 와 손자가 모두 사라졌는지.
fn all_gone(dir: &Path) -> bool {
    (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        !alive(dir, "a.pid") && !alive(dir, "b.pid")
    })
}

fn start_cli(logins: &Logins, cli: &Path) -> Started {
    start(logins, "claude", |s, conn, on| {
        s.start_fake(conn, cli, on);
        Ok(())
    })
    .expect("started")
}

/// 프로세스 없이 이벤트만 흘리는 로그인.
fn start_with(logins: &Logins, events: Vec<Event>) -> Started {
    start(logins, "claude", |_, _, on| {
        events.into_iter().for_each(on);
        Ok(())
    })
    .expect("started")
}

/// `forward` 를 끝까지 돌려 화면 JSON 을 모은다. 이벤트마다 `on` 을 먼저 부른다.
pub(super) fn events(ctx: &Ctx, session: Started, on: impl Fn(&Value)) -> Vec<Value> {
    let seen = RefCell::new(Vec::new());
    forward(ctx, session, &|e: LoginEvent| {
        let e = serde_json::to_value(e).expect("json");
        on(&e);
        seen.borrow_mut().push(e);
    });
    seen.into_inner()
}

pub(super) fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|e| e["type"].as_str().unwrap()).collect()
}

pub(super) fn busy() -> AppError {
    AppError::new(ErrorCode::TooMany, &[("field", "login"), ("n", "1")])
}

pub(super) fn free(logins: &Logins) -> bool {
    logins.begin(Turn::Logout, |_| Ok(())).is_ok()
}

/// T12.4: 취소 → 1초 안에 프로세스 0개, 재확인 뒤 `cancelled`. 도는 동안만 `login:claude` 가 그 주소로 열린다.
#[test]
fn t12_4_cancel_kills_tree_rechecks_and_sends_cancelled() {
    let f = Fixture::new("session-cancel");
    let Some(cli) = fake(&f, &hanging()) else {
        return;
    };
    let (cache, logins) = (SignedIn::new(), Logins::default());
    cache.signed_in.set(false);
    let ctx = Ctx {
        logins: &logins,
        cache: &cache,
        ..f.ctx()
    };
    let opened = RefCell::new(Vec::new());
    let open = |url: &str| {
        opened.borrow_mut().push(url.to_owned());
        Ok(())
    };
    let got = events(&ctx, start_cli(&logins, &cli), |e| {
        match e["type"].as_str() {
            Some("url") => {
                open_link(&logins, "login:claude", open).expect("running login url");
                assert!(open_link(&logins, "login:codex", open).is_err());
                cancel(&logins, "claude").expect("cancel");
            }
            Some("cancelled") => assert!(free(&logins), "끝 이벤트를 받으면 자리가 비어 있다"),
            _ => {}
        }
    });
    assert!(all_gone(&f.dir), "process left");
    assert_eq!(
        got,
        [
            json!({"type": "started"}),
            json!({"type": "url", "url": URL}),
            json!({"type": "cancelled"}),
        ]
    );
    assert_eq!(*cache.calls.borrow(), ["recheck"]);
    assert_eq!(
        claude_state(&get(&ctx).expect("after")),
        Some("loginNeeded")
    );
    let ended = open_link(&logins, "login:claude", open);
    assert_eq!(ended, Err(format_error("target", "usage:anthropic")));
    assert_eq!(*opened.borrow(), [URL]);
}

/// T12.4: 앱 종료 → 프로세스 0개, 재확인(CLI 실행)·끝 이벤트 없음, 새 로그인·로그아웃은 거부.
#[test]
fn t12_4_close_kills_tree_without_recheck_and_refuses_new_login() {
    let f = Fixture::new("session-close");
    let Some(cli) = fake(&f, &hanging()) else {
        return;
    };
    let (cache, logins) = (SignedIn::new(), Logins::default());
    let ctx = Ctx {
        logins: &logins,
        cache: &cache,
        ..f.ctx()
    };
    let got = events(&ctx, start_cli(&logins, &cli), |e| {
        if e["type"] == "url" {
            logins.close();
        }
    });
    assert!(all_gone(&f.dir), "process left");
    assert_eq!(kinds(&got), ["started", "url"]);
    assert!(cache.calls.borrow().is_empty());
    assert!(!free(&logins));
}

/// T12.15: 로그아웃이 도는 중 앱 종료 → `close` 가 돌아올 때 이미 CLI 가 없고(앱은 바로 끝난다), 재확인(CLI 실행) 없음.
#[test]
fn t12_15_close_kills_running_logout_without_recheck() {
    let f = Fixture::new("session-close-logout");
    let Some(cli) = fake(&f, &hanging()) else {
        return;
    };
    let (cache, logins) = (SignedIn::new(), Logins::default());
    let ctx = Ctx {
        logins: &logins,
        cache: &cache,
        ..f.ctx()
    };
    let (closer, dir) = (logins.clone(), f.dir.clone());
    let exit = std::thread::spawn(move || {
        let ready = (0..500).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            std::fs::read_to_string(dir.join("b.pid")).is_ok_and(|p| p.ends_with('\n'))
        });
        assert!(ready, "pids written");
        closer.close();
        (alive(&dir, "a.pid"), all_gone(&dir))
    });
    let run = |id: &str, cancel| Sessions::logout_fake(id, &cli, cancel);
    let out = logout(&ctx, "claude", run);
    let (left_at_close, gone) = exit.join().expect("close");
    assert!(!left_at_close && gone, "logout process left");
    assert_eq!(out.err(), Some(AppError::new(ErrorCode::Cancelled, &[])));
    assert!(cache.calls.borrow().is_empty());
}

/// 끝 넷 모두 캐시를 건너뛴 재확인 한 번 뒤에 나가고, 그 결과가 다음 settings_get 에 보인다.
/// T12.13: 도는 동안의 settings_get 은 그 연결이 `loggingIn`.
#[test]
fn every_end_event_follows_a_recheck_seen_by_next_get() {
    let f = Fixture::new("session-ends");
    for (end, kind) in [
        (Event::Finished, "finished"),
        (Event::Failed, "failed"),
        (Event::Expired, "timedOut"),
        (Event::Cancelled, "cancelled"),
    ] {
        let (cache, logins) = (SignedIn::new(), Logins::default());
        cache.signed_in.set(false);
        let ctx = Ctx {
            logins: &logins,
            cache: &cache,
            ..f.ctx()
        };
        assert_eq!(claude_state(&get(&ctx).expect("before")), Some("connected"));
        let got = events(&ctx, start_with(&logins, vec![end]), |e| {
            let running = e["type"] == "started";
            assert_eq!(cache.calls.borrow().len(), usize::from(!running), "{kind}");
            let state = claude_state(&get(&ctx).expect("during"));
            assert_eq!(state == Some("loggingIn"), running, "{kind} {state:?}");
        });
        assert_eq!(kinds(&got), ["started", kind]);
        let after = get(&ctx).expect("after");
        assert_eq!(claude_state(&after), Some("loginNeeded"), "{kind}");
        match kind {
            "finished" => assert_eq!(got[1]["overview"], json!(after)),
            "failed" => {
                let params = [("provider", "L_CONN_CLAUDE"), ("card", "L_AI_LOGIN_FAILED")];
                let error = AppError::new(ErrorCode::Login, &params);
                assert_eq!(got[1]["code"], "E_LOGIN");
                assert_eq!(got[1]["params"], json!(error)["params"]);
            }
            _ => assert_eq!(got[1], json!({"type": kind})),
        }
    }
}

/// F12: CLI 로그인 명령 실패(주소 뒤 실패·끝 이벤트 없이 끊김)만 카드에 `L_AI_LOGIN_FAILED`, 시간 초과·취소는 카드 문구 없음.
#[test]
fn cli_login_failure_reaches_the_card() {
    let f = Fixture::new("session-card");
    for (end, card) in [
        (
            vec![Event::Url(URL.into()), Event::Failed],
            json!("L_AI_LOGIN_FAILED"),
        ),
        (vec![], json!("L_AI_LOGIN_FAILED")),
        (vec![Event::Expired], Value::Null),
        (vec![Event::Cancelled], Value::Null),
    ] {
        let (cache, logins) = (SignedIn::new(), Logins::default());
        let ctx = Ctx {
            logins: &logins,
            cache: &cache,
            ..f.ctx()
        };
        let got = events(&ctx, start_with(&logins, end), |_| {});
        let last = got.last().expect("end event");
        assert_eq!(last["params"]["card"], card, "{last}");
    }
}

/// 재확인 중에도 '도는 중': 두 번째 로그인·로그아웃은 아무것도 띄우지 않고 거부. 재확인이 패닉해도 자리는 비워진다.
#[test]
fn second_login_and_logout_are_refused_until_recheck_ends() {
    struct Rechecking<'a>(&'a Fixture, &'a Logins);
    impl Status for Rechecking<'_> {
        fn snapshot(&self) -> Option<Vec<StatusRow>> {
            None
        }
        fn refresh(&self) -> Vec<StatusRow> {
            Vec::new()
        }
        fn refresh_now(&self) -> Vec<StatusRow> {
            let second = start(self.1, "codex", |_, _, _| panic!("second login ran"));
            assert_eq!(second.err(), Some(busy()));
            let ctx = Ctx {
                logins: self.1,
                ..self.0.ctx()
            };
            let out = logout(&ctx, "codex", |_, _| panic!("logout ran"));
            assert_eq!(out.err(), Some(busy()));
            panic!("recheck panicked");
        }
    }
    let (f, logins) = (Fixture::new("session-busy"), Logins::default());
    let ctx = Ctx {
        logins: &logins,
        cache: &Rechecking(&f, &logins),
        ..f.ctx()
    };
    let session = start_with(&logins, vec![Event::Finished]);
    let ran = catch_unwind(AssertUnwindSafe(|| events(&ctx, session, |_| {})));
    let why = ran.expect_err("recheck panics");
    assert_eq!(why.downcast_ref(), Some(&"recheck panicked"));
    assert!(free(&logins));
}

/// 로그아웃이 도는 동안의 로그인도 거부, 시작 실패(CLI 없음 등)는 그 오류 그대로이고 자리를 잡지 않는다.
#[test]
fn login_during_logout_is_refused_and_failed_start_frees_the_slot() {
    let f = Fixture::new("session-logout");
    let (cache, logins) = (SignedIn::new(), Logins::default());
    let ctx = Ctx {
        logins: &logins,
        cache: &cache,
        ..f.ctx()
    };
    let out = logout(&ctx, "claude", |_, _| {
        let second = start(&logins, "codex", |_, _, _| panic!("login ran"));
        assert_eq!(second.err(), Some(busy()));
        let during = get(&ctx).expect("during logout");
        assert_eq!(claude_state(&during), Some("connected"));
        Ok(())
    });
    assert!(out.is_ok());
    let missing = AppError::new(ErrorCode::CliMissing, &[("provider", "Claude")]);
    let failed = start(&logins, "claude", |_, _, _| Err(missing.clone()));
    assert_eq!(failed.err(), Some(missing));
    assert!(free(&logins));
}

/// 코드는 도는 로그인의 표준 입력으로만 간다. 형식 밖·도는 로그인 없음은 거부하고 오류에 코드를 싣지 않는다.
#[test]
fn login_code_reaches_running_cli_only() {
    let f = Fixture::new("session-code");
    let body = format!("echo '{URL}'\nread line\necho \"$line\" > @/code.txt");
    let Some(cli) = fake(&f, &body) else {
        return;
    };
    let (cache, logins) = (SignedIn::new(), Logins::default());
    let ctx = Ctx {
        logins: &logins,
        cache: &cache,
        ..f.ctx()
    };
    let got = events(&ctx, start_cli(&logins, &cli), |e| {
        if e["type"] == "url" {
            let bad = send_code(&logins, "claude", "secret code").expect_err("space");
            assert!(!format!("{bad:?}").contains("secret"), "{bad:?}");
            send_code(&logins, "claude", "abc#123").expect("sent");
        }
    });
    assert_eq!(kinds(&got), ["started", "url", "finished"]);
    let code = std::fs::read_to_string(f.dir.join("code.txt")).expect("code file");
    assert_eq!(code, "abc#123\n");
    let late = send_code(&logins, "claude", "abc#123");
    let want = AppError::new(ErrorCode::Login, &[("provider", "L_CONN_CLAUDE")]);
    assert_eq!(late, Err(want));
}

#[test]
fn login_commands_reject_connections_without_cli_login() {
    let logins = Logins::default();
    let want = format_error("provider", "claude");
    for id in [
        "chatgpt",
        "agy",
        "anthropic",
        "",
        "Claude",
        "codex ",
        "OpenRouter",
    ] {
        let started = start(&logins, id, |_, _, _| panic!("login ran"));
        assert_eq!(started.err(), Some(want.clone()), "{id:?}");
        assert_eq!(cancel(&logins, id), Err(want.clone()), "{id:?}");
        assert_eq!(send_code(&logins, id, "abc"), Err(want.clone()), "{id:?}");
    }
    assert_eq!(
        send_code(&logins, "openrouter", "abc"),
        Err(want),
        "코드 붙여넣기는 CLI 만"
    );
    assert_eq!(cancel(&logins, "codex"), Ok(()), "도는 로그인 없음");
    assert_eq!(cancel(&logins, "openrouter"), Ok(()), "도는 로그인 없음");
    assert!(free(&logins));
}

/// F13: 401 로 쉬던 사용량 자동 조회는 다시 로그인하면 풀린다(끝난 뒤 다음 조회가 바로 돈다).
#[test]
fn login_ends_the_unauthorized_usage_rest() {
    use crate::ai::usage::Failure;
    let calls = std::sync::Arc::new(AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&calls);
    let fetch = move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(Failure::Unauthorized)
    };
    let usage = UsageCache::fake_source("claude", fetch, chrono::Utc::now);
    usage.get("claude", false);
    usage.get("claude", false);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "rests after 401");
    let (f, logins) = (Fixture::new("login-resume"), Logins::default());
    let ctx = Ctx {
        logins: &logins,
        usage: &usage,
        ..f.ctx()
    };
    let got = events(&ctx, start_with(&logins, vec![Event::Finished]), |_| {});
    assert_eq!(kinds(&got), ["started", "finished"]);
    usage.get("claude", false);
    assert_eq!(calls.load(Ordering::SeqCst), 2, "fetched again after login");
}
