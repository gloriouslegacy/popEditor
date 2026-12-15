use super::*;
use crate::ai::workdir::WorkDir;
use crate::redact::redact_registered;
use serde_json::json;
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::time::Duration;

const TOKEN: &str = "codex-usage-access-token-9f31";
const ACCOUNT: &str = "codex-usage-account-77ab";
const OTHER: &str = "codex-usage-other-secret-55cd";

type Sent = [(&'static str, String)];

#[path = "codex_account_tests.rs"]
mod account;

/// 결과만 보는 조회. 계정 지문은 `account` 테스트가 본다.
fn fetch_with(
    dir: &Path,
    get: impl FnOnce(&Sent) -> Result<Vec<u8>, UsageFail>,
) -> Result<CodexUsage, Failure> {
    super::fetch_with(dir, get).1
}

fn auth() -> Value {
    json!({
        "OPENAI_API_KEY": null,
        "tokens": { "id_token": OTHER, "access_token": TOKEN, "refresh_token": OTHER, "account_id": ACCOUNT },
        "last_refresh": "2026-12-14T00:00:00Z"
    })
}

fn reply() -> Vec<u8> {
    json!({
        "plan_type": "plus",
        "rate_limit": {
            "primary_window": { "used_percent": 9, "limit_window_seconds": 18000, "reset_at": 1_893_553_445 },
            "secondary_window": { "used_percent": 92.4, "limit_window_seconds": 604800, "reset_at": 1_893_553_446 }
        }
    })
    .to_string()
    .into_bytes()
}

fn home(auth: &[u8], config: Option<&str>) -> WorkDir {
    let dir = WorkDir::create().expect("temp dir");
    fs::write(dir.path().join("auth.json"), auth).expect("auth.json");
    if let Some(config) = config {
        fs::write(dir.path().join("config.toml"), config).expect("config.toml");
    }
    dir
}

/// 요청이 나가면 안 되는 조회.
fn without_request(dir: &Path) -> Result<CodexUsage, Failure> {
    fetch_with(dir, |_| panic!("must not send a request"))
}

fn kinds(body: Value) -> Option<Vec<(WindowKind, f64)>> {
    match parse_usage(body.to_string().as_bytes())? {
        CodexUsage::Read { windows, .. } => Some(
            windows
                .into_iter()
                .map(|w| (w.kind, w.used_percent))
                .collect(),
        ),
        other => panic!("{other:?}"),
    }
}

fn masked() -> bool {
    [TOKEN, ACCOUNT]
        .iter()
        .all(|s| !redact_registered(s).contains(s))
}

/// 다른 테스트가 같은 값을 쓰는 중이 아닐 때, 둘 다 가림 목록에 없는지 본다.
fn released() -> bool {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    [TOKEN, ACCOUNT].iter().all(|s| redact_registered(s) == *s)
}

#[test]
fn t13_3_reads_windows_and_plan_with_the_stored_token() {
    let dir = home(auth().to_string().as_bytes(), Some("model = \"m\"\n"));
    let got = fetch_with(dir.path(), |sent: &Sent| {
        let want = [
            ("Authorization", format!("Bearer {TOKEN}")),
            ("ChatGPT-Account-Id", ACCOUNT.to_owned()),
        ];
        assert_eq!(sent, want);
        Ok(reply())
    });
    let at = |secs| DateTime::from_timestamp(secs, 0);
    let window = |kind, used_percent, resets_at| UsageWindow {
        kind,
        used_percent,
        resets_at,
    };
    assert_eq!(
        got,
        Ok(CodexUsage::Read {
            windows: vec![
                window(WindowKind::FiveHour, 9.0, at(1_893_553_445)),
                window(WindowKind::Weekly, 92.4, at(1_893_553_446)),
            ],
            plan: Some("plus".into()),
        })
    );
}

#[test]
fn t13_3_api_key_login_is_not_a_subscription() {
    for file in [
        json!({ "OPENAI_API_KEY": OTHER }),
        json!({ "OPENAI_API_KEY": OTHER, "tokens": null }),
    ] {
        for config in [None, Some("profile = \"work\"")] {
            let dir = home(file.to_string().as_bytes(), config);
            assert_eq!(
                without_request(dir.path()),
                Ok(CodexUsage::NotSubscription),
                "{config:?}"
            );
        }
    }
}

#[test]
fn t13_3_missing_token_needs_app_server() {
    let empty = WorkDir::create().expect("temp dir");
    assert_eq!(
        without_request(empty.path()),
        Ok(CodexUsage::NeedsAppServer)
    );
    let tokens = |access: Value, account: Value| json!({ "tokens": { "access_token": access, "account_id": account } });
    for file in [
        json!({}),
        json!({ "OPENAI_API_KEY": null, "tokens": null }),
        json!({ "OPENAI_API_KEY": OTHER, "tokens": {} }),
        tokens(json!(TOKEN), json!(null)),
        tokens(json!(""), json!(ACCOUNT)),
        tokens(json!("a".repeat(8193)), json!(ACCOUNT)),
        tokens(json!(TOKEN), json!("a".repeat(129))),
        tokens(json!(format!("{TOKEN}\r\nX: 1")), json!(ACCOUNT)),
        tokens(json!(TOKEN), json!("계정")),
    ] {
        let dir = home(file.to_string().as_bytes(), None);
        let got = without_request(dir.path());
        assert_eq!(got, Ok(CodexUsage::NeedsAppServer), "{file}");
    }
}

#[test]
fn t13_3_other_server_settings_need_app_server() {
    let cases = [
        ("", true),
        (
            "[profiles.work]\nchatgpt_base_url = \"https://a.example\"",
            true,
        ),
        ("# profile = \"work\"\nmodel = '''\nprofile = 1\n'''", true),
        (
            "chatgpt_base_url = \"https://chatgpt.com/backend-api/\"",
            true,
        ),
        (
            "chatgpt_base_url = \"https://chatgpt.com/backend-api\"",
            true,
        ),
        ("profile = \"work\"", false),
        ("\"profile\" = \"work\"", false),
        (
            "chatgpt_base_url = \"https://a.example/backend-api/\"",
            false,
        ),
        (
            "chatgpt_base_url = \"http://chatgpt.com/backend-api/\"",
            false,
        ),
        ("chatgpt_base_url = 1", false),
        ("model = ", false),
    ];
    for (config, direct) in cases {
        let dir = home(auth().to_string().as_bytes(), Some(config));
        let sent = Cell::new(false);
        let got = fetch_with(dir.path(), |_| {
            sent.set(true);
            Ok(reply())
        });
        assert_eq!(sent.get(), direct, "{config}");
        assert_eq!(got != Ok(CodexUsage::NeedsAppServer), direct, "{config}");
    }
}

#[test]
fn t13_3_windows_are_told_apart_by_length_then_position() {
    use WindowKind::{FiveHour, Weekly};
    let window = |secs: Value, used: Value| json!({ "used_percent": used, "limit_window_seconds": secs, "reset_at": 1 });
    let body = |first: Value, second: Value| json!({ "rate_limit": { "primary_window": first, "secondary_window": second } });
    let (five, week, odd) = (json!(18000), json!(604800), json!(2_592_000));
    let cases = [
        (
            body(window(week.clone(), json!(1)), window(five, json!(2))),
            Some(vec![(Weekly, 1.0), (FiveHour, 2.0)]),
        ),
        (
            body(window(odd.clone(), json!(1)), window(json!(null), json!(2))),
            Some(vec![(FiveHour, 1.0), (Weekly, 2.0)]),
        ),
        (
            body(window(week, json!(1)), window(odd, json!(2))),
            Some(vec![(Weekly, 1.0)]),
        ),
        (
            body(json!(null), window(json!(604800), json!(250))),
            Some(vec![(Weekly, 100.0)]),
        ),
        (body(window(json!(18000), json!("9")), json!(null)), None),
        (json!({ "plan_type": "plus", "rate_limit": null }), None),
        (json!([]), None),
    ];
    for (body, want) in cases {
        assert_eq!(kinds(body.clone()), want, "{body}");
    }
    assert_eq!(parse_usage(b"not json"), None);
}

#[test]
fn plan_is_cleaned_and_unreadable_reset_time_is_dropped() {
    let usage = |plan: Value, reset: Value| {
        let body = json!({ "plan_type": plan, "rate_limit": { "primary_window": { "used_percent": 1, "reset_at": reset } } });
        match parse_usage(body.to_string().as_bytes()) {
            Some(CodexUsage::Read { windows, plan }) => (plan, windows[0].resets_at),
            other => panic!("{other:?}"),
        }
    };
    let long = "p".repeat(41);
    assert_eq!(
        usage(json!("p\u{1b}r\u{202E}o"), json!("soon")),
        (Some("pro".into()), None)
    );
    assert_eq!(
        usage(json!(long), json!(i64::MAX)),
        (Some("p".repeat(40)), None)
    );
    assert_eq!(usage(json!(3), json!(null)), (None, None));
}

#[test]
fn t13_3_request_failures_keep_only_the_kind() {
    let cause = format!("{TOKEN} https://chatgpt.com/");
    let cases = [
        (UsageFail::Refused, Failure::Unauthorized),
        (UsageFail::Limited(Some(90)), Failure::RateLimited(Some(90))),
        (UsageFail::Limited(None), Failure::RateLimited(None)),
        (UsageFail::Timeout, Failure::Timeout),
        (UsageFail::Cancelled, Failure::Cancelled),
        (UsageFail::TooLarge, Failure::TooLarge),
        (UsageFail::Connect { cause }, Failure::Network),
        (UsageFail::Status(302), Failure::Status(302)),
    ];
    let dir = home(auth().to_string().as_bytes(), None);
    for (fail, want) in cases {
        assert_eq!(fetch_with(dir.path(), |_| Err(fail)), Err(want));
    }
    assert!(released());
}

#[test]
fn t13_11_token_is_masked_only_while_the_request_runs() {
    let dir = home(auth().to_string().as_bytes(), None);
    let got = fetch_with(dir.path(), |_| {
        assert!(masked());
        Ok(reply())
    });
    let shown = format!("{got:?}");
    assert!(got.is_ok() && released());
    for secret in [TOKEN, ACCOUNT, OTHER] {
        assert!(!shown.contains(secret), "{shown}");
    }

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        fetch_with(dir.path(), |_| panic!("request panicked"))
    }));
    assert!(panicked.is_err() && released());
}

/// 취소된 조회가 늦게 끝나도 같은 토큰을 쓰는 다음 조회의 가림이 풀리지 않는다.
#[test]
fn t13_11_late_end_of_a_fetch_does_not_unmask_the_next_one() {
    let dir = home(auth().to_string().as_bytes(), None);
    let (started, wait) = mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            fetch_with(dir.path(), move |_| {
                started.send(()).expect("receiver");
                std::thread::sleep(Duration::from_millis(100));
                Err(UsageFail::Cancelled)
            })
        });
        wait.recv().expect("first fetch started");
        let next = fetch_with(dir.path(), |_| {
            std::thread::sleep(Duration::from_millis(300));
            assert!(masked());
            Ok(reply())
        });
        assert!(next.is_ok());
    });
}

#[test]
fn t13_11_broken_login_file_shows_only_the_kind() {
    let whole = auth().to_string();
    let broken = [
        whole[..whole.len() - 5].to_owned(),
        format!("{TOKEN} {ACCOUNT}"),
        json!({ "tokens": TOKEN }).to_string(),
        json!({ "tokens": { "access_token": [TOKEN], "account_id": ACCOUNT } }).to_string(),
        String::new(),
    ];
    for file in broken {
        let dir = home(file.as_bytes(), None);
        let got = without_request(dir.path());
        assert_eq!(format!("{got:?}"), "Err(Unreadable)");
    }
    let not_utf8 = home(b"{\"tokens\":\"\xff\"}", None);
    assert_eq!(without_request(not_utf8.path()), Err(Failure::Unreadable));
    assert!(released());
}

#[test]
fn t13_11_cli_files_are_left_untouched() {
    let dir = home(auth().to_string().as_bytes(), Some("model = \"m\"\n"));
    let snapshot = || {
        let mut files: Vec<_> = fs::read_dir(dir.path())
            .expect("list")
            .map(|e| {
                let path = e.expect("entry").path();
                let modified = path.metadata().and_then(|m| m.modified());
                let bytes = fs::read(&path).expect("read");
                (path, modified.expect("modified"), bytes)
            })
            .collect();
        files.sort();
        files
    };
    let before = snapshot();
    for reply in [Ok(reply()), Err(UsageFail::Refused)] {
        let _ = fetch_with(dir.path(), |_| reply);
    }
    assert_eq!((before.len(), snapshot()), (2, before));
}

/// 토큰을 다루는 코드는 로그를 남기지 않고, 프로세스를 띄우거나 파일을 쓰지 않는다.
#[test]
fn t13_11_production_code_has_no_log_process_or_write() {
    let (code, _) = include_str!("codex.rs")
        .split_once("#[cfg(test)]")
        .expect("test module");
    for word in [
        "log::",
        "print!",
        "println!",
        "Command",
        "fs::write",
        "create",
        "OpenOptions",
        "fs::rename",
        "refresh",
    ] {
        assert!(!code.contains(word), "{word}");
    }
}

#[test]
fn files_over_64kib_fail_and_the_limit_itself_is_read() {
    let padded = |len: usize| {
        let mut file = auth().to_string();
        file.push_str(&" ".repeat(len - file.len()));
        file
    };
    let at_limit = home(padded(64 << 10).as_bytes(), None);
    assert!(fetch_with(at_limit.path(), |_| Ok(reply())).is_ok());
    let over = home(padded((64 << 10) + 1).as_bytes(), None);
    assert_eq!(without_request(over.path()), Err(Failure::TooLarge));
    let config = "#".repeat((64 << 10) + 1);
    let over = home(auth().to_string().as_bytes(), Some(&config));
    assert_eq!(without_request(over.path()), Err(Failure::TooLarge));
}

#[test]
fn only_regular_files_are_read() {
    let not_regular = Err(Failure::File(io::ErrorKind::InvalidInput));
    let dir = WorkDir::create().expect("temp dir");
    let auth_path = dir.path().join("auth.json");
    fs::create_dir(&auth_path).expect("folder");
    assert_eq!(without_request(dir.path()), not_regular);

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        fs::remove_dir(&auth_path).expect("remove folder");
        let pipe = dir.path().join("pipe");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.expect("mkfifo").success());
        symlink(&pipe, &auth_path).expect("link to pipe");
        assert_eq!(without_request(dir.path()), not_regular);

        fs::remove_file(&auth_path).expect("remove link");
        let real = home(auth().to_string().as_bytes(), None);
        symlink(real.path().join("auth.json"), &auth_path).expect("link to file");
        assert!(fetch_with(dir.path(), |_| Ok(reply())).is_ok());
    }
}

#[test]
fn printable_checks_length_and_ascii() {
    let ok = |v: &str| printable(Some(v.to_owned()), 8).is_some();
    assert!(ok("a") && ok("a ~.-_=8"));
    for bad in ["", "123456789", "a\nb", "a\tb", "a\u{7f}", "가"] {
        assert!(!ok(bad), "{bad:?}");
    }
}

#[test]
fn codex_home_follows_the_f13_rules() {
    use io::ErrorKind::{NotFound, PermissionDenied};
    let base = std::env::temp_dir();
    let (home, cwd, abs) = (base.join("h"), base.join("cwd"), base.join("abs"));
    let env = |v: &Path| Some(v.as_os_str().to_owned());
    let dir = |value, home: Option<&Path>, cwd: io::Result<PathBuf>| {
        codex_home(value, home.map(Into::into), cwd)
    };
    let cases = [
        (None, Some(home.as_path()), Ok(home.join(".codex"))),
        (env("".as_ref()), Some(&home), Ok(home.join(".codex"))),
        (env("rel/x".as_ref()), Some(&home), Ok(cwd.join("rel/x"))),
        (env("~/x".as_ref()), Some(&home), Ok(cwd.join("~/x"))),
        (env(&abs), Some(&home), Ok(abs.clone())),
        (None, Some("rel".as_ref()), Err(Failure::File(NotFound))),
        (None, None, Err(Failure::File(NotFound))),
    ];
    for (value, home, want) in cases {
        assert_eq!(dir(value.clone(), home, Ok(cwd.clone())), want, "{value:?}");
    }
    let denied = || Err(PermissionDenied.into());
    let rel = dir(env("rel".as_ref()), Some(&home), denied());
    assert_eq!(rel, Err(Failure::File(PermissionDenied)));
    assert_eq!(dir(env(&abs), None, denied()), Ok(abs));
}

#[test]
#[ignore = "실제 codex 로그인 파일과 회사 서버를 쓴다: POPEDITOR_REAL_CLI=codex"]
fn real_codex_usage() {
    if std::env::var("POPEDITOR_REAL_CLI").as_deref() != Ok("codex") {
        return;
    }
    match fetch(Arc::default()).1.expect("usage") {
        CodexUsage::Read { windows, .. } => {
            for w in windows {
                println!("{:?} {}%", w.kind, w.used_percent);
            }
        }
        other => println!("{other:?}"),
    }
}
