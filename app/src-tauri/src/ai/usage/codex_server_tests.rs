use super::*;
use crate::ai::usage::{UsageWindow, WindowKind};
use chrono::DateTime;
use std::ffi::OsString;

const LONG: Duration = Duration::from_secs(10);
const READY: &str = r#"echo '{"id":1,"result":{"userAgent":"x"}}'"#;

/// 가짜 app-server 를 쓴 폴더. 받은 줄은 `in.log`, `CODEX_HOME` 은 `home.log`, stdin 이 닫히면 `closed.log`, 자기와 손자 pid 는 `pids`.
/// `body` 의 `got N` 은 N 줄을 받을 때까지 기다린다. sh 를 못 쓰는 OS 면 None(Windows 는 단계 7).
fn server(tag: &str, body: &str) -> Option<PathBuf> {
    if !platform::fake_cli_supported() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("popeditor-server-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create dir");
    let script = format!(
        "ls > '{dir}/cwd.log'\ncd '{dir}'\n\
         printf '%s\\n' \"$@\" > argv.log\nprintf '%s' \"$CODEX_HOME\" > home.log\n: > in.log\nexec 3<&0\n\
         (cat <&3 >> in.log; echo > closed.log) > /dev/null &\n\
         sleep 600 > /dev/null &\nprintf '%s\\n' $$ $! > pids\n\
         got() {{ until [ \"$(wc -l < in.log)\" -ge \"$1\" ]; do sleep 0.01; done; }}\n{body}",
        dir = dir.display()
    );
    platform::write_fake_cli(&dir, "codex", &script);
    // 방금 쓴 파일의 fd 가 다른 테스트 스레드의 fork 에 상속된 틈(ETXTBSY)을 기다린다(fake_cli::write 와 같은 한계).
    thread::sleep(Duration::from_millis(100));
    Some(dir)
}

fn ask(dir: &Path, deadline: Duration, cancel: &AtomicBool) -> Result<CodexUsage, Failure> {
    let dirs = [dir.to_path_buf()];
    let locate = |cmd: &str| discover::find(cmd, None, &dirs);
    fetch_with(locate, dir, deadline, cancel)
}

fn record(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap_or_default()
}

/// 서버와 손자가 5초 안에 모두 없어졌는지. 좀비(Z)는 죽은 것으로 본다.
fn all_gone(dir: &Path) -> bool {
    let pids = record(dir, "pids");
    assert_eq!(pids.lines().count(), 2, "server and grandchild started");
    let alive = |pid: &str| {
        std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
            !s.rsplit_once(") ")
                .is_some_and(|(_, st)| st.starts_with('Z'))
        })
    };
    let start = Instant::now();
    while pids.lines().any(alive) {
        if start.elapsed() > Duration::from_secs(5) {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}

fn messages(log: &str) -> Vec<Value> {
    log.lines()
        .map(|l| serde_json::from_str(l).expect("one JSON per line"))
        .collect()
}

fn limits_reply(primary: Value, secondary: Value) -> Value {
    json!({ "rateLimits": { "primary": primary, "secondary": secondary, "planType": "plus" } })
}

fn kinds(result: &Value) -> Option<Vec<(WindowKind, f64)>> {
    let Some(CodexUsage::Read { windows, .. }) = parse(result) else {
        return None;
    };
    let pairs = windows.into_iter().map(|w| (w.kind, w.used_percent));
    Some(pairs.collect())
}

/// 앞 응답 전에는 다음 것을 보내지 않고, 끝까지 stdin 을 열어 두며, 서버가 보낸 요청에는 답하지 않는다.
#[test]
fn asks_in_order_with_stdin_open_and_ignores_everything_else() {
    let reply = json!({ "id": 2, "result": limits_reply(
        json!({ "usedPercent": 9, "windowDurationMins": 300, "resetsAt": 1_900_000_000 }),
        json!({ "usedPercent": 92, "windowDurationMins": 10080, "resetsAt": null }),
    ) });
    let body = format!(
        r#"head -c 200000 /dev/zero >&2
        got 1
        echo 'not json'
        echo '{{"method":"account/updated","params":{{}}}}'
        echo '{{"id":1,"method":"item/commandExecution/requestApproval","params":{{}}}}'
        echo '{{"id":2,"result":{{}}}}'
        sleep 0.3
        cp in.log first.log
        {READY}
        got 3
        echo '{{"id":2,"method":"item/fileChange/requestApproval","params":{{}}}}'
        echo '{{"id":1,"error":{{"message":"late"}}}}'
        sleep 0.3
        echo '{reply}'
        wait"#
    );
    let Some(dir) = server("order", &body) else {
        return;
    };
    let name = OsString::from(dir.file_name().expect("name"));
    let parent = dir.parent().expect("parent").to_path_buf();
    let token_home = codex::codex_home(Some(name), None, Ok(parent)).expect("home");
    let got = ask(&token_home, LONG, &AtomicBool::default());
    let gone = all_gone(&dir);
    let [argv, cwd, first, sent, home] =
        ["argv.log", "cwd.log", "first.log", "in.log", "home.log"].map(|f| record(&dir, f));
    let closed = dir.join("closed.log").exists();
    std::fs::remove_dir_all(&dir).expect("cleanup");

    let window = |kind, used_percent, resets_at| UsageWindow {
        kind,
        used_percent,
        resets_at,
    };
    let expected = CodexUsage::Read {
        windows: vec![
            window(
                WindowKind::FiveHour,
                9.0,
                DateTime::from_timestamp(1_900_000_000, 0),
            ),
            window(WindowKind::Weekly, 92.0, None),
        ],
        plan: Some("plus".into()),
    };
    assert_eq!(got, Ok(expected));
    assert_eq!((argv.as_str(), cwd.as_str()), ("app-server\n", ""));
    assert_eq!([Path::new(&home), token_home.as_path()], [&*dir; 2]);
    let client = json!({ "name": "popEditor", "version": env!("CARGO_PKG_VERSION") });
    let all = [
        json!({ "method": "initialize", "id": 1, "params": { "clientInfo": client } }),
        json!({ "method": "initialized", "params": {} }),
        json!({ "method": "account/rateLimits/read", "id": 2 }),
    ];
    assert_eq!(messages(&first), all[..1]);
    assert_eq!(messages(&sent), all);
    assert!(!closed, "stdin closed before the reply");
    assert!(gone, "process left");
}

#[test]
fn failures_by_kind_leave_no_process() {
    let cap = limits::get().usage_output_max_bytes;
    let short = Duration::from_secs(1);
    let cases = [
        (
            "one-line",
            format!("head -c {} /dev/zero\nwait", cap + 1),
            LONG,
            Failure::TooLarge,
        ),
        (
            "many-lines",
            "yes '{\"method\":\"noise\"}'".into(),
            LONG,
            Failure::TooLarge,
        ),
        ("exit", "got 1\nexit 0".into(), LONG, Failure::Unreadable),
        (
            "refused",
            format!(
                "got 1\n{READY}\ngot 3\n\
                 echo '{{\"id\":2,\"error\":{{\"message\":\"Not logged in\"}}}}'\nwait"
            ),
            LONG,
            Failure::Unauthorized,
        ),
        ("no-reply", "wait".into(), short, Failure::Timeout),
        (
            "half-way",
            format!("got 1\n{READY}\nwait"),
            short,
            Failure::Timeout,
        ),
    ];
    for (tag, body, deadline, expected) in cases {
        let Some(dir) = server(tag, &body) else {
            return;
        };
        let got = ask(&dir, deadline, &AtomicBool::default());
        let gone = all_gone(&dir);
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!((got, gone), (Err(expected), true), "{tag}");
    }
    let missing = fetch_with(|_| None, Path::new("h"), LONG, &AtomicBool::default());
    assert_eq!(missing, Err(Failure::Missing));
}

#[test]
fn cancel_leaves_no_process() {
    let body = format!("got 1\n{READY}\ngot 3\necho > asked.log\nwait");
    let Some(dir) = server("cancel", &body) else {
        return;
    };
    let cancel = AtomicBool::default();
    let got = thread::scope(|s| {
        s.spawn(|| {
            let start = Instant::now();
            while !dir.join("asked.log").exists() && start.elapsed() < LONG {
                thread::sleep(Duration::from_millis(10));
            }
            cancel.store(true, Ordering::Relaxed);
        });
        ask(&dir, LONG * 2, &cancel)
    });
    let gone = all_gone(&dir);
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!((got, gone), (Err(Failure::Cancelled), true));
}

#[test]
fn error_replies_are_refused_only_when_login_is_missing() {
    let cases = [
        (
            "codex account authentication required to read rate limits",
            Failure::Unauthorized,
        ),
        (
            "failed to fetch: 401 Unauthorized; body: a@b.c",
            Failure::Unauthorized,
        ),
        (
            "failed to fetch: 500 Internal Server Error",
            Failure::Unreadable,
        ),
        ("Method not found", Failure::Unreadable),
    ];
    for (message, expected) in cases {
        let line = json!({ "id": 2, "error": { "code": -32600, "message": message } });
        let got = reply(line.to_string().as_bytes(), 2);
        assert_eq!(got, Some(Err(expected)), "{message}");
    }
    let bare = reply(br#"{"id":2,"error":null}"#, 2);
    assert_eq!(bare, Some(Err(Failure::Unreadable)));
}

#[test]
fn window_length_decides_the_kind_and_position_is_the_fallback() {
    let w =
        |percent: i32, mins: Value| json!({ "usedPercent": percent, "windowDurationMins": mins });
    let (five, week) = (WindowKind::FiveHour, WindowKind::Weekly);
    let cases = [
        (
            w(1, json!(10080)),
            w(2, json!(300)),
            vec![(week.clone(), 1.0), (five.clone(), 2.0)],
        ),
        (
            w(1, json!(null)),
            w(2, json!(60)),
            vec![(five.clone(), 1.0), (week.clone(), 2.0)],
        ),
        (
            w(1, json!(u64::MAX)),
            json!(null),
            vec![(five.clone(), 1.0)],
        ),
        (
            w(1, json!(300)),
            w(2, json!(300)),
            vec![(five.clone(), 1.0)],
        ),
        (json!(null), w(140, json!(10080)), vec![(week, 100.0)]),
    ];
    for (primary, secondary, expected) in cases {
        let result = limits_reply(primary, secondary);
        assert_eq!(kinds(&result), Some(expected), "{result}");
    }
}

#[test]
fn result_without_a_usable_window_is_none() {
    let no_percent = json!({ "usedPercent": "9", "windowDurationMins": 300 });
    for result in [
        json!(null),
        json!({}),
        json!({ "rateLimits": null }),
        limits_reply(no_percent, json!(null)),
    ] {
        assert_eq!(parse(&result), None, "{result}");
    }
}

#[test]
#[ignore = "실제 codex CLI 와 로그인을 쓴다: POPEDITOR_REAL_CLI=codex"]
fn real_codex_server_usage() {
    if std::env::var("POPEDITOR_REAL_CLI").as_deref() != Ok("codex") {
        return;
    }
    match fetch(Arc::default()).expect("usage") {
        CodexUsage::Read { windows, .. } => {
            for w in windows {
                println!("{:?} {}%", w.kind, w.used_percent);
            }
        }
        other => panic!("{other:?}"),
    }
}
