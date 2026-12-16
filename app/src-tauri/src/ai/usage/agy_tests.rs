// T13.4 Antigravity: 버전 문턱 3구간·버전 모름·남은 비율 변환·모델 실행 흔적. 출력 모양은 명세의 [추정] 칸대로 만든 가짜.
use super::*;
use crate::ai::fake_cli::{record, slow, tree, write};
use chrono::TimeZone;
use serde_json::json;

const LONG: Duration = Duration::from_secs(10);
const SHORT: Duration = Duration::from_millis(500);

fn bucket(window: &str, remaining: Value) -> Value {
    json!({ "window": window, "remaining_fraction": remaining,
        "reset_time": "2030-01-02T03:04:05Z", "disabled": false })
}

fn output(groups: Value) -> String {
    json!({ "command": { "name": "usage", "data": { "groups": groups } } }).to_string()
}

fn gemini(buckets: Value) -> Value {
    json!({ "name": "Gemini", "buckets": buckets })
}

fn kinds(stdout: &str) -> Option<Vec<(WindowKind, f64)>> {
    let value: Value = serde_json::from_str(stdout).ok()?;
    let windows = parse(&value)?;
    Some(
        windows
            .into_iter()
            .map(|w| (w.kind, w.used_percent))
            .collect(),
    )
}

/// `--version` 이면 `version` 을 실행하고 끝, 아니면 `usage` 를 실행한다. 부를 때마다 첫 인자를 `calls.log` 에 덧붙인다.
fn script(version: &str, usage: &str) -> String {
    format!(
        "printf '%s\\n' \"$1\" >> \"$(dirname \"$0\")/calls.log\"\n\
         if [ \"$1\" = --version ]; then {version}; exit $?; fi\n{usage}"
    )
}

fn says(version: &str) -> String {
    format!("printf '%s\\n' '{version}'")
}

fn healthy() -> String {
    format!(
        "printf '%s' '{}'",
        output(json!([gemini(json!([bucket("5h", json!(0.25))]))]))
    )
}

fn go(dir: &Path, deadline: Duration, ran: &AtomicBool) -> Result<Vec<UsageWindow>, Failure> {
    let dirs = [dir.to_path_buf()];
    fetch_with(
        |cmd| discover::find(cmd, None, &dirs),
        deadline,
        Arc::default(),
        ran,
    )
}

#[test]
fn version_is_the_first_three_part_number() {
    let cases = [
        ("1.5.22\n", Some((1, 5, 22))),
        ("agy v1.5.21 (abc123)\n", Some((1, 5, 21))),
        ("Antigravity 2 build 1.1.11.\n", Some((1, 1, 11))),
        ("1.2.3.4", None),
        ("10.0.3-beta", Some((10, 0, 3))),
        ("1.5", None),
        ("dev", None),
        ("", None),
    ];
    for (text, expected) in cases {
        assert_eq!(version_of(text), expected, "{text:?}");
    }
}

#[test]
fn args_by_version_threshold() {
    let usage: Option<&[&str]> = Some(&["usage", "--output-format", "json"]);
    let prompt: Option<&[&str]> = Some(&["-p", "/usage"]);
    let cases = [
        (Some((1, 5, 22)), usage),
        (Some((2, 0, 0)), usage),
        (Some((1, 5, 21)), prompt),
        (Some((1, 1, 11)), prompt),
        (Some((1, 1, 10)), None),
        (Some((0, 9, 99)), None),
        (None, None),
    ];
    for (version, expected) in cases {
        assert_eq!(usage_args(version), expected, "{version:?}");
    }
}

/// 버전 4개 경계와 버전 모름: 실행 인자, 또는 사용량 명령을 띄우지 않음(`--version` 한 번뿐).
#[test]
fn t13_4_version_thresholds_pick_the_command_or_skip_it() {
    let (ok, old) = (
        Ok(vec![(WindowKind::FiveHour, 75.0)]),
        Err(Failure::Outdated),
    );
    let cases = [
        (
            "agy-1522",
            says("1.5.22"),
            "usage\n--output-format\njson\n",
            ok.clone(),
        ),
        ("agy-1521", says("1.5.21"), "-p\n/usage\n", ok.clone()),
        ("agy-1111", says("1.1.11"), "-p\n/usage\n", ok),
        ("agy-1110", says("1.1.10"), "--version\n", old.clone()),
        ("agy-dev", says("dev"), "--version\n", old.clone()),
        ("agy-vfail", "exit 3".into(), "--version\n", old),
    ];
    for (tag, version, argv, expected) in cases {
        let Some(dir) = write(tag, "agy", &script(&version, &healthy())) else {
            return;
        };
        let got = go(&dir, LONG, &AtomicBool::new(false));
        let logs = ["argv.log", "env.log", "cwd.log", "stdin.log"].map(|f| record(&dir, f));
        let calls = record(&dir, "calls.log");
        std::fs::remove_dir_all(&dir).expect("cleanup");

        let got = got.map(|ws| ws.into_iter().map(|w| (w.kind, w.used_percent)).collect());
        assert_eq!(got, expected, "{tag}");
        let names: Vec<_> = logs[1]
            .lines()
            .filter_map(|l| l.split('=').next())
            .collect();
        assert!(logs[1].is_empty(), "{tag} key env left: {names:?}");
        assert_eq!([&logs[0], &logs[2], &logs[3]], [argv, "", ""], "{tag}");
        let expected_calls = match argv {
            "--version\n" => "--version\n".to_owned(),
            _ => format!("--version\n{}", &argv[..argv.find('\n').unwrap() + 1]),
        };
        assert_eq!(calls, expected_calls, "{tag}");
    }
}

#[test]
fn t13_4_used_percent_is_one_minus_remaining_and_clamped() {
    let out = output(json!([gemini(json!([
        bucket("5h", json!(0.25)),
        bucket("weekly", json!(1.5)),
    ]))]));
    let expected = vec![(WindowKind::FiveHour, 75.0), (WindowKind::Weekly, 0.0)];
    assert_eq!(kinds(&out), Some(expected));
    let out = output(json!([gemini(json!([bucket("weekly", json!(-0.2))]))]));
    assert_eq!(kinds(&out), Some(vec![(WindowKind::Weekly, 100.0)]));
}

#[test]
fn t13_4_disabled_other_groups_and_unknown_windows_are_skipped() {
    let mut off = bucket("5h", json!(0.9));
    off["disabled"] = json!(true);
    let out = output(json!([
        { "name": "Claude", "buckets": [bucket("5h", json!(0.1))] },
        gemini(json!([
            off,
            bucket("monthly", json!(0.5)),
            bucket("5h", json!("0.3")),
            bucket("5h", json!(0.6)),
            bucket("5h", json!(0.0)),
            bucket("weekly", json!(1)),
        ])),
    ]));
    let expected = vec![(WindowKind::FiveHour, 40.0), (WindowKind::Weekly, 0.0)];
    assert_eq!(kinds(&out), Some(expected));
}

#[test]
fn reset_time_is_read_and_unreadable_one_only_drops_the_time() {
    let out = output(json!([gemini(json!([bucket("5h", json!(0.5))]))]));
    let value: Value = serde_json::from_str(&out).expect("json");
    let at = Utc.with_ymd_and_hms(2030, 1, 2, 3, 4, 5).unwrap();
    assert_eq!(parse(&value).expect("window")[0].resets_at, Some(at));
    let mut b = bucket("5h", json!(0.5));
    b["reset_time"] = json!("soon");
    let value: Value = serde_json::from_str(&output(json!([gemini(json!([b]))]))).expect("json");
    assert_eq!(parse(&value).expect("window")[0].resets_at, None);
}

#[test]
fn t13_4_missing_fields_or_no_usable_window_is_none() {
    let mut off = bucket("5h", json!(0.5));
    off["disabled"] = json!(true);
    let cases = [
        json!({}).to_string(),
        json!({ "command": { "data": {} } }).to_string(),
        output(json!([])),
        output(json!([gemini(json!([]))])),
        output(json!([gemini(json!([off]))])),
        output(json!([{ "name": "Claude", "buckets": [bucket("5h", json!(0.1))] }])),
        output(json!([gemini(json!([bucket("5h", json!(null))]))])),
        output(json!([gemini(json!([{ "remaining_fraction": 0.5 }]))])),
    ];
    for out in cases {
        assert_eq!(kinds(&out), None, "{out}");
    }
}

#[test]
fn t13_4_failures_by_kind() {
    let cap = limits::get().usage_output_max_bytes;
    let big = format!("head -c {} /dev/zero", cap + 1);
    let cases = [
        ("agy-big", big, LONG, Failure::TooLarge),
        ("agy-text", "echo no".into(), LONG, Failure::Unreadable),
        ("agy-empty", output(json!([])), LONG, Failure::Unreadable),
        ("agy-slow", slow(5), SHORT, Failure::Timeout),
    ];
    for (tag, usage, deadline, expected) in cases {
        let usage = match usage.starts_with('{') {
            true => format!("printf '%s' '{usage}'"),
            false => usage,
        };
        let Some(dir) = write(tag, "agy", &script(&says("1.5.22"), &usage)) else {
            return;
        };
        let got = go(&dir, deadline, &AtomicBool::new(false));
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(got, Err(expected), "{tag}");
    }
    let missing = fetch_with(|_| None, LONG, Arc::default(), &AtomicBool::new(false));
    assert_eq!(missing, Err(Failure::Missing));
}

/// 턴 수 1 이상이 보이면 값을 쓰지 않고, 그 뒤 조회는 CLI 를 찾지도 띄우지도 않는다.
#[test]
fn t13_4_model_run_trace_stops_all_later_lookups() {
    let groups = json!([gemini(json!([bucket("5h", json!(0.5))]))]);
    let mut nested: Value = serde_json::from_str(&output(groups.clone())).expect("json");
    nested["command"]["stats"] = json!({ "turns": 2 });
    let mut zero = nested.clone();
    zero["command"]["stats"] = json!({ "turns": 0, "num_turns": 0.5 });
    let top = json!({ "num_turns": 1, "command": { "data": { "groups": groups } } });
    let cases = [
        ("agy-ran", nested, true),
        ("agy-ran-top", top, true),
        ("agy-zero", zero, false),
    ];
    for (tag, value, traced) in cases {
        let usage = format!("printf '%s' '{value}'");
        let Some(dir) = write(tag, "agy", &script(&says("1.5.22"), &usage)) else {
            return;
        };
        let ran = AtomicBool::new(false);
        let first = go(&dir, LONG, &ran);
        let later = go(&dir, LONG, &ran);
        let calls = record(&dir, "calls.log");
        std::fs::remove_dir_all(&dir).expect("cleanup");

        if traced {
            let stopped = Err(Failure::ModelRan);
            assert_eq!((first, later), (stopped.clone(), stopped), "{tag}");
            assert_eq!(calls, "--version\nusage\n", "{tag}");
        } else {
            assert_eq!(first, later, "{tag}");
            assert!(first.is_ok(), "{tag}");
            assert_eq!(calls, "--version\nusage\n".repeat(2), "{tag}");
        }
    }
    let located = AtomicBool::new(false);
    let ran = AtomicBool::new(true);
    let locate = |_: &str| {
        located.store(true, Ordering::SeqCst);
        None
    };
    let got = fetch_with(locate, LONG, Arc::default(), &ran);
    assert_eq!((got, located.into_inner()), (Err(Failure::ModelRan), false));
}

/// 마감·취소 모두 손자까지 죽는다. 손자 pid 는 /proc 로 본다(`write` 가 Some 인 OS 에만 있음).
#[test]
fn t13_4_deadline_and_cancel_leave_no_process() {
    for (tag, cancelled) in [("agy-cancel", true), ("agy-deadline", false)] {
        let pid_dir =
            std::env::temp_dir().join(format!("popeditor-{tag}-pid-{}", std::process::id()));
        std::fs::create_dir_all(&pid_dir).expect("create dir");
        let pid_file = pid_dir.join("grandchild.pid");
        let Some(dir) = write(tag, "agy", &script(&says("1.5.22"), &tree(&pid_file))) else {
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
        let locate = |cmd: &str| discover::find(cmd, None, &dirs);
        let got = fetch_with(locate, deadline, cancel, &AtomicBool::new(false));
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

#[test]
#[ignore = "실제 agy CLI 와 로그인을 쓴다: POPEDITOR_REAL_CLI=agy"]
fn real_agy_usage() {
    if std::env::var("POPEDITOR_REAL_CLI").as_deref() != Ok("agy") {
        return;
    }
    for w in fetch(Arc::default()).expect("usage") {
        println!("{:?} {}%", w.kind, w.used_percent);
    }
}
