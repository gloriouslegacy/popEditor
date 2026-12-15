// 설정·로그인 변화 때 사용량 값 버리기 테스트(commands_tests.rs 의 하위 모듈): T13.8 로그인·로그아웃·쓰지 않음·끔,
// T13.12 조회 중 끔. 가짜 CLI 만 쓴다(sh 를 못 쓰는 OS 는 단계 7).
use super::super::conn_commands::set_enabled;
use super::super::login_commands::logout;
use super::super::login_session::{forward, start};
use super::super::usage_prefs::{set_usage, UsagePrefs};
use super::login_session::alive;
use super::*;
use crate::ai::auth::cli_login::Event;
use crate::ai::fake_cli::{ok, tree};
use crate::ai::usage::{Failure, Usage, UsageWindow, WindowKind};
use crate::platform;
use std::cell::Cell;
use std::sync::Arc;
use std::time::Duration;

const EMPTY: Usage = Usage {
    windows: Vec::new(),
    plan: None,
    fetched_at: None,
    failure: None,
    hidden: false,
};

/// 실행마다 `runs` 에 한 줄 남기고 `action` 을 하는 가짜 claude 를 `Fixture.usage` 가 찾는 폴더에 쓴다.
fn with_cli(name: &str, action: impl FnOnce(&Fixture) -> String) -> Option<Fixture> {
    if !platform::fake_cli_supported() {
        return None;
    }
    let f = Fixture::new(name);
    let runs = f.dir.join("runs");
    let body = format!(
        "cat > /dev/null\necho run >> '{}'\n{}",
        runs.display(),
        action(&f)
    );
    platform::write_fake_cli(&f.dir, "claude", &body);
    // 방금 쓴 파일의 fd 가 다른 테스트 스레드의 fork 에 상속된 틈(ETXTBSY)을 기다린다(fake_cli::write 와 같은 한계).
    std::thread::sleep(Duration::from_millis(100));
    Some(f)
}

fn answering(name: &str) -> Option<Fixture> {
    let limits = r#"[{"kind":"session","percent":9.0,"resets_at":"2099-06-01T00:00:00Z"}]"#;
    let result =
        format!(r#"[{{"type":"result","usage_report":{{"rate_limits":{{"limits":{limits}}}}}}}]"#);
    with_cli(name, |_| ok(&result))
}

fn fetched(f: &Fixture) -> Usage {
    let usage = f.usage.get("claude", true).expect("claude source");
    assert_eq!(usage.windows.len(), 1, "{usage:?}");
    usage
}

fn kept(f: &Fixture) -> Usage {
    f.usage.kept("claude").expect("claude source")
}

fn sub_usage(f: &Fixture, on: bool) -> Result<(), AppError> {
    let prefs = UsagePrefs {
        sub_usage: on,
        ..UsagePrefs::default()
    };
    set_usage(&f.store, &f.usage, prefs)
}

type Off = fn(&Fixture) -> Result<(), AppError>;

/// `구독 사용량 조회` 끔, `이 앱에서 쓰지 않음` 켬.
const OFF: [(&str, Off); 2] = [
    ("sub-usage", |f| sub_usage(f, false)),
    ("not-used", |f| {
        set_enabled(&f.ctx(), "claude", false).map(drop)
    }),
];

/// 재확인이 도는 사이 앞 계정의 값이 들어온 상태.
struct LateValue<'a>(&'a Fixture);

impl Status for LateValue<'_> {
    fn snapshot(&self) -> Option<Vec<StatusRow>> {
        None
    }

    fn refresh(&self) -> Vec<StatusRow> {
        panic!("login and logout must not use the cached recheck");
    }

    fn refresh_now(&self) -> Vec<StatusRow> {
        fetched(self.0);
        Vec::new()
    }
}

fn until(done: impl Fn() -> bool) {
    let met = (0..800).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        done()
    });
    assert!(met, "condition not met");
}

/// T13.12: 조회 중 끔 → 기다리던 요청은 값 없이 끝나고 프로세스 0개, 새 실행 0회.
#[test]
fn t13_12_turning_off_kills_the_running_fetch_and_starts_no_other() {
    for (name, off) in OFF {
        let Some(f) = with_cli(&format!("flush-run-{name}"), |f| tree(&f.dir.join("pid"))) else {
            return;
        };
        let asked = std::thread::scope(|s| {
            let asking = s.spawn(|| f.usage.get("claude", true));
            until(|| f.dir.join("pid").is_file());
            assert!(alive(&f.dir, "pid"), "{name}: grandchild runs before off");
            off(&f).expect("saved");
            asking.join().expect("request ends").expect("claude source")
        });
        let cancelled = Usage {
            failure: Some(Failure::Cancelled),
            ..EMPTY
        };
        assert_eq!((asked, kept(&f)), (cancelled, EMPTY), "{name}");
        until(|| !alive(&f.dir, "pid"));
        let runs = std::fs::read_to_string(f.dir.join("runs")).expect("runs");
        assert_eq!(runs, "run\n", "{name}");
    }
}

/// T13.8: 저장이 되면 값을 버리고, 저장에 실패하면(E_SAVE) 그대로 둔다.
#[test]
fn t13_8_turning_off_drops_the_value_only_after_saving() {
    for (name, off) in OFF {
        let Some(f) = answering(&format!("flush-save-{name}")) else {
            return;
        };
        let value = fetched(&f);
        let blocker = f.dir.join("settings.json");
        std::fs::create_dir(&blocker).expect("block the file");
        let failed = AppError::new(ErrorCode::Save, &[("path", "settings.json")]);
        assert_eq!(off(&f), Err(failed), "{name}");
        assert_eq!(kept(&f), value, "{name}");

        std::fs::remove_dir(&blocker).expect("unblock the file");
        off(&f).expect("saved");
        assert_eq!(kept(&f), EMPTY, "{name}");
    }
}

#[test]
fn turning_on_or_changing_another_connection_keeps_the_value() {
    let Some(f) = answering("flush-keep") else {
        return;
    };
    let value = fetched(&f);
    sub_usage(&f, true).expect("saved");
    set_enabled(&f.ctx(), "claude", true).expect("saved");
    set_enabled(&f.ctx(), "codex", false).expect("saved");
    assert_eq!(kept(&f), value);
}

/// T13.8: 로그아웃은 시작할 때, 그리고 성공이든 실패든 재확인까지 끝난 뒤 값을 버린다.
#[test]
fn t13_8_logout_drops_the_value_at_start_and_after_recheck() {
    let Some(f) = answering("flush-logout") else {
        return;
    };
    let ctx = Ctx {
        cache: &LateValue(&f),
        ..f.ctx()
    };
    for result in [Ok(()), Err(AppError::new(ErrorCode::Login, &[]))] {
        fetched(&f);
        let out = logout(&ctx, "claude", |_, _| {
            assert_eq!(kept(&f), EMPTY, "start {result:?}");
            result.clone()
        });
        assert_eq!(out.map(drop), result);
        assert_eq!(kept(&f), EMPTY, "end {result:?}");
    }
}

/// T13.8: 로그인은 시작할 때, 그리고 어떤 끝이든 재확인 뒤 끝 이벤트를 보내기 전에 값을 버린다.
#[test]
fn t13_8_login_drops_the_value_before_the_start_and_end_events() {
    let Some(f) = answering("flush-login") else {
        return;
    };
    let ctx = Ctx {
        cache: &LateValue(&f),
        ..f.ctx()
    };
    for end in [
        Event::Finished,
        Event::Failed,
        Event::Expired,
        Event::Cancelled,
    ] {
        fetched(&f);
        let session = start(&f.logins, "claude", |_, _, on| {
            on(end);
            Ok(())
        })
        .expect("started");
        let events = Cell::new(0);
        forward(&ctx, session, &|_| {
            events.set(events.get() + 1);
            assert_eq!(kept(&f), EMPTY, "event {}", events.get());
        });
        assert_eq!(events.get(), 2);
    }
}

/// OpenRouter 만 있는 캐시와 그 조회 수. 키링이 잠겼으면 키 잠김, 아니면 오늘 무료 요청 창 하나.
fn openrouter() -> (UsageCache, Arc<AtomicUsize>) {
    let fetches = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&fetches);
    let fetch = move || {
        counted.fetch_add(1, Ordering::SeqCst);
        if keys::any_locked() {
            return Err(Failure::KeyLocked);
        }
        let window = UsageWindow {
            kind: WindowKind::FreeToday {
                used: 20,
                limit: 50,
            },
            used_percent: 40.0,
            resets_at: None,
        };
        Ok(vec![window].into())
    };
    let cache = UsageCache::fake_source("openrouter", fetch, chrono::Utc::now);
    (cache, fetches)
}

/// F13 키링 잠김: 잠금 풀기가 거절되면 키 잠김 값과 쉼이 그대로, 풀리면 버려져 다음 조회가 바로 돈다.
#[test]
fn unlocking_the_keyring_restarts_the_openrouter_fetch() {
    let _store = keys::tests::store_lock();
    let f = Fixture::new("flush-unlock");
    let (usage, fetches) = openrouter();
    let ctx = Ctx {
        keys: &OsKeys,
        usage: &usage,
        ..f.ctx()
    };
    save_key(&ctx, "anthropic", "sk-flush-test-0e1f").expect("saved");
    platform::cred_test_lock(false);
    let locked = usage.get("openrouter", false).expect("openrouter source");
    assert_eq!(locked.failure, Some(Failure::KeyLocked));

    unlock_keys(&ctx).expect("refusal is not an error");
    assert_eq!(usage.get("openrouter", false), Some(locked));
    assert_eq!(fetches.load(Ordering::SeqCst), 1);

    platform::cred_test_lock(true);
    unlock_keys(&ctx).expect("unlocked");
    let open = usage.get("openrouter", false).expect("openrouter source");
    assert_eq!((open.failure, open.windows.len()), (None, 1));
    assert_eq!(fetches.load(Ordering::SeqCst), 2);
    delete_key(&ctx, "anthropic").expect("cleanup");
}

/// 다른 연결의 키를 등록·교체·삭제해도 OpenRouter 값은 그대로다. OpenRouter 는 키 명령의 대상이 아니다(E_FORMAT).
#[test]
fn key_commands_keep_the_openrouter_value() {
    let f = Fixture::new("flush-keys");
    let (usage, fetches) = openrouter();
    let ctx = Ctx {
        usage: &usage,
        ..f.ctx()
    };
    let value = usage.get("openrouter", false).expect("openrouter source");
    save_key(&ctx, "anthropic", "sk-flush-test-1a2b").expect("saved");
    save_key(&ctx, "anthropic", "sk-flush-test-3c4d").expect("replaced");
    delete_key(&ctx, "anthropic").expect("deleted");
    for result in [
        save_key(&ctx, "openrouter", "sk-flush-test-5e6f"),
        delete_key(&ctx, "openrouter"),
    ] {
        assert_eq!(result.map(drop), Err(format_error("id", "anthropic")));
    }
    assert_eq!(usage.get("openrouter", false), Some(value));
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
}
