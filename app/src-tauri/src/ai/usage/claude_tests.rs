use super::*;
use crate::ai::fake_cli::{fail, ok, record, slow, tree, write};
use chrono::TimeZone;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Instant;

const LONG: Duration = Duration::from_secs(10);

fn output(limits: Value) -> String {
    json!([
        { "type": "system", "subtype": "init" },
        { "type": "result", "num_turns": 0, "usage_report": {
            "session": { "total_cost_usd": 0 },
            "rate_limits": { "limits": limits, "extra_usage": { "is_enabled": false } }
        } }
    ])
    .to_string()
}

fn limit(kind: &str, percent: Value) -> Value {
    json!({ "kind": kind, "group": "g", "percent": percent, "severity": "normal",
        "resets_at": "2030-01-02T03:04:05.600000+00:00", "scope": null, "is_active": false })
}

fn scoped(name: &str, percent: i32) -> Value {
    let mut l = limit("weekly_scoped", json!(percent));
    l["scope"] = json!({ "model": { "display_name": name }, "surface": null });
    l
}

fn kinds(stdout: &str) -> Option<Vec<(WindowKind, f64)>> {
    let windows = parse(stdout)?;
    Some(
        windows
            .into_iter()
            .map(|w| (w.kind, w.used_percent))
            .collect(),
    )
}

fn go(dir: &Path, deadline: Duration) -> Result<Vec<UsageWindow>, Failure> {
    let dirs = [dir.to_path_buf()];
    fetch_with(
        |cmd| discover::find(cmd, None, &dirs),
        deadline,
        Arc::default(),
    )
}

/// 가짜 CLI 로 한 번 조회하고 폴더를 지운다. sh 를 못 쓰는 OS 면 None.
fn once(tag: &str, action: &str, deadline: Duration) -> Option<Result<Vec<UsageWindow>, Failure>> {
    let dir = write(tag, "claude", action)?;
    let got = go(&dir, deadline);
    std::fs::remove_dir_all(&dir).expect("cleanup");
    Some(got)
}

#[test]
fn model_weekly_is_kept_apart_from_weekly() {
    let out = output(json!([
        limit("session", json!(12)),
        limit("weekly_all", json!(34.5)),
        scoped("Nova", 99),
    ]));
    let expected = vec![
        (WindowKind::FiveHour, 12.0),
        (WindowKind::Weekly, 34.5),
        (WindowKind::ModelWeekly("Nova".into()), 99.0),
    ];
    assert_eq!(kinds(&out), Some(expected));
}

#[test]
fn one_known_window_is_enough_and_unusable_ones_are_skipped() {
    let out = output(json!([
        limit("monthly", json!(1)),
        limit("session", json!("12")),
        limit("weekly_scoped", json!(3)),
        scoped("\n", 4),
        7,
        limit("weekly_all", json!(140)),
    ]));
    assert_eq!(kinds(&out), Some(vec![(WindowKind::Weekly, 100.0)]));
}

#[test]
fn repeated_windows_keep_only_the_first() {
    let out = output(json!([
        limit("session", json!(1)),
        scoped("Nova", 2),
        limit("weekly_all", json!(3)),
        limit("session", json!(4)),
        limit("weekly_all", json!(5)),
        scoped("No\u{200B}va", 6),
        scoped("Luna", 7),
    ]));
    let expected = vec![
        (WindowKind::FiveHour, 1.0),
        (WindowKind::ModelWeekly("Nova".into()), 2.0),
        (WindowKind::Weekly, 3.0),
        (WindowKind::ModelWeekly("Luna".into()), 7.0),
    ];
    assert_eq!(kinds(&out), Some(expected));
}

#[test]
fn windows_beyond_the_cap_are_dropped() {
    let cap = limits::get().usage_windows_max;
    let names: Vec<_> = (0..=cap).map(|i| format!("M{i}")).collect();
    let many: Vec<_> = names.iter().map(|n| scoped(n, 1)).collect();
    let expected: Vec<_> = names[..cap]
        .iter()
        .map(|n| (WindowKind::ModelWeekly(n.clone()), 1.0))
        .collect();
    assert_eq!(kinds(&output(json!(many))), Some(expected));
}

#[test]
fn unreadable_reset_time_only_drops_the_time() {
    for bad in [json!(null), json!("soon"), json!(5)] {
        let mut l = limit("session", json!(8));
        l["resets_at"] = bad;
        let got = parse(&output(json!([l]))).expect("window");
        assert_eq!((got[0].used_percent, got[0].resets_at), (8.0, None));
    }
}

#[test]
fn missing_fields_or_no_usable_window_is_none() {
    let no_plan = json!([{ "type": "result", "usage_report": { "rate_limits": null } }]);
    let no_report = json!([{ "type": "result", "result": "ok" }]);
    let cases = [
        String::new(),
        "not json".into(),
        "{}".into(),
        "[]".into(),
        no_plan.to_string(),
        no_report.to_string(),
        output(json!([])),
        output(json!([limit("monthly", json!(1))])),
    ];
    for out in cases {
        assert_eq!(parse(&out), None, "{out}");
    }
}

#[test]
fn runs_fixed_args_in_empty_dir_without_keys_or_stdin() {
    let out = output(json!([limit("session", json!(12))]));
    let Some(dir) = write("usage-ok", "claude", &ok(&out)) else {
        return;
    };
    let got = go(&dir, LONG);
    let logs = ["argv.log", "env.log", "cwd.log", "stdin.log"].map(|f| record(&dir, f));
    std::fs::remove_dir_all(&dir).expect("cleanup");

    let resets_at =
        Utc.with_ymd_and_hms(2030, 1, 2, 3, 4, 5).unwrap() + chrono::Duration::milliseconds(600);
    let expected = UsageWindow {
        kind: WindowKind::FiveHour,
        used_percent: 12.0,
        resets_at: Some(resets_at),
    };
    assert_eq!(got, Ok(vec![expected]));
    let argv = "-p\n/usage\n--output-format\njson\n--verbose\n--no-session-persistence\n\
        --safe-mode\n--tools\n\n--permission-mode\ndontAsk\n";
    let names: Vec<_> = logs[1]
        .lines()
        .filter_map(|l| l.split('=').next())
        .collect();
    assert!(logs[1].is_empty(), "key env left: {names:?}");
    assert_eq!([&logs[0], &logs[2], &logs[3]], [argv, "", ""]);
}

#[test]
fn failures_by_kind() {
    let cap = limits::get().usage_output_max_bytes;
    let big = format!("head -c {} /dev/zero", cap + 1);
    let cases = [
        (
            "usage-login",
            fail(1, "Not logged in"),
            LONG,
            Failure::Unreadable,
        ),
        ("usage-big", big, LONG, Failure::TooLarge),
        (
            "usage-slow",
            slow(5),
            Duration::from_millis(300),
            Failure::Timeout,
        ),
    ];
    for (tag, action, deadline, expected) in cases {
        let Some(got) = once(tag, &action, deadline) else {
            return;
        };
        assert_eq!(got, Err(expected), "{tag}");
    }
    let missing = fetch_with(|_| None, LONG, Arc::default());
    assert_eq!(missing, Err(Failure::Missing));
}

/// 마감·취소 모두 손자까지 죽는다. 손자 pid 는 /proc 로 본다(`write` 가 Some 인 OS 에만 있음).
#[test]
fn deadline_and_cancel_leave_no_process() {
    for (tag, cancelled) in [("usage-cancel", true), ("usage-deadline", false)] {
        let pid_dir =
            std::env::temp_dir().join(format!("popeditor-{tag}-pid-{}", std::process::id()));
        std::fs::create_dir_all(&pid_dir).expect("create dir");
        let pid_file = pid_dir.join("grandchild.pid");
        let Some(dir) = write(tag, "claude", &tree(&pid_file)) else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let (flag, seen) = (Arc::clone(&cancel), pid_file.clone());
        let setter = std::thread::spawn(move || {
            let start = Instant::now();
            while !seen.is_file() && start.elapsed() < LONG {
                std::thread::sleep(Duration::from_millis(10));
            }
            flag.store(cancelled, Ordering::Relaxed);
        });
        let deadline = if cancelled {
            LONG
        } else {
            Duration::from_secs(2)
        };
        let dirs = [dir.clone()];
        let got = fetch_with(|cmd| discover::find(cmd, None, &dirs), deadline, cancel);
        setter.join().expect("setter");
        let pid = std::fs::read_to_string(&pid_file).expect("pid file");
        let start = Instant::now();
        while alive(pid.trim()) && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let left = alive(pid.trim());
        std::fs::remove_dir_all(&dir).expect("cleanup");
        std::fs::remove_dir_all(&pid_dir).expect("cleanup");

        let expected = if cancelled {
            Failure::Cancelled
        } else {
            Failure::Timeout
        };
        assert_eq!((got, left), (Err(expected), false), "{tag}");
    }
}

/// 좀비(Z)는 죽은 것으로 본다.
fn alive(pid: &str) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
        !s.rsplit_once(") ")
            .is_some_and(|(_, st)| st.starts_with('Z'))
    })
}

/// Claude 로그인 파일을 읽지 않는다: 이 파일의 테스트 밖 코드에 파일 읽기가 없다.
#[test]
fn production_code_reads_no_file() {
    let source = include_str!("claude.rs");
    let (code, _) = source.split_once("#[cfg(test)]").expect("test module");
    for word in ["fs::", "File", "credentials", ".claude"] {
        assert!(!code.contains(word), "{word}");
    }
}

#[test]
#[ignore = "실제 claude CLI 와 로그인을 쓴다: POPEDITOR_REAL_CLI=claude"]
fn real_claude_usage() {
    if std::env::var("POPEDITOR_REAL_CLI").as_deref() != Ok("claude") {
        return;
    }
    for w in fetch(Arc::default()).expect("usage") {
        let kind = match w.kind {
            WindowKind::ModelWeekly(_) => "ModelWeekly".into(),
            other => format!("{other:?}"),
        };
        println!("{kind} {}%", w.used_percent);
    }
}
