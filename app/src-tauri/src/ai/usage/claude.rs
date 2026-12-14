// ai usage claude: 공식 CLI 의 `/usage` 출력에서 사용량 창을 읽는다(spec F13). 로그인 파일은 읽지 않는다.
use super::{model_name, percent, Failure, UsageWindow, WindowKind};
use crate::ai::exec::{self, ExecResult, ExecSpec};
use crate::ai::workdir::WorkDir;
use crate::ai::{discover, CLAUDE};
use chrono::{DateTime, Utc};
use popeditor_core::limits;
use serde_json::Value;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

const ARGS: [&str; 7] = [
    "-p",
    "/usage",
    "--output-format",
    "json",
    "--verbose",
    "--no-session-persistence",
    "--safe-mode",
];

/// 조회 한 번. `cancel` 이 서거나 마감을 넘기면 CLI 트리를 죽이고 끝난다.
pub(crate) fn fetch(cancel: Arc<AtomicBool>) -> Result<Vec<UsageWindow>, Failure> {
    let deadline = Duration::from_secs(limits::get().usage_cli_deadline_secs);
    fetch_with(discover::locate, deadline, cancel)
}

fn fetch_with(
    locate: impl Fn(&str) -> Option<PathBuf>,
    deadline: Duration,
    cancel: Arc<AtomicBool>,
) -> Result<Vec<UsageWindow>, Failure> {
    let program = locate(CLAUDE.command).ok_or(Failure::Missing)?;
    let work = WorkDir::create().map_err(|e| Failure::Exec(e.kind()))?;
    let spec = ExecSpec {
        program,
        args: ARGS.iter().map(OsString::from).collect(),
        stdin: None,
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: work.path().to_path_buf(),
        deadline,
        max_output: limits::get().usage_output_max_bytes,
        cancel: Some(cancel),
    };
    match exec::run(&spec) {
        ExecResult::Ran(o) if o.timed_out => Err(Failure::Timeout),
        ExecResult::Ran(o) if o.truncated => Err(Failure::TooLarge),
        ExecResult::Ran(o) => parse(&o.out.stdout).ok_or(Failure::Unreadable),
        ExecResult::Cancelled => Err(Failure::Cancelled),
        ExecResult::NotFound => Err(Failure::Missing),
        ExecResult::Failed(e) => Err(Failure::Exec(e.kind())),
    }
}

/// 출력 배열에서 `usage_report` 를 가진 원소의 창 목록. 쓸 수 있는 창이 없으면 None.
fn parse(stdout: &str) -> Option<Vec<UsageWindow>> {
    let items: Vec<Value> = serde_json::from_str(stdout).ok()?;
    let windows: Vec<_> = items
        .iter()
        .find_map(|i| i.pointer("/usage_report/rate_limits/limits")?.as_array())?
        .iter()
        .filter_map(window)
        .collect();
    (!windows.is_empty()).then_some(windows)
}

/// 모르는 kind, 숫자가 아닌 percent, 이름 없는 모델별 창은 건너뛴다.
fn window(limit: &Value) -> Option<UsageWindow> {
    let kind = match limit["kind"].as_str()? {
        "session" => WindowKind::FiveHour,
        "weekly_all" => WindowKind::Weekly,
        "weekly_scoped" => {
            let name = limit["scope"]["model"]["display_name"].as_str()?;
            WindowKind::ModelWeekly(model_name(name)?)
        }
        _ => return None,
    };
    let resets_at = limit["resets_at"]
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.with_timezone(&Utc));
    Some(UsageWindow {
        kind,
        used_percent: percent(&limit["percent"])?,
        resets_at,
    })
}

#[cfg(test)]
mod tests {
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
    fn once(
        tag: &str,
        action: &str,
        deadline: Duration,
    ) -> Option<Result<Vec<UsageWindow>, Failure>> {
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

        let resets_at = Utc.with_ymd_and_hms(2030, 1, 2, 3, 4, 5).unwrap()
            + chrono::Duration::milliseconds(600);
        let expected = UsageWindow {
            kind: WindowKind::FiveHour,
            used_percent: 12.0,
            resets_at: Some(resets_at),
        };
        assert_eq!(got, Ok(vec![expected]));
        let argv =
            "-p\n/usage\n--output-format\njson\n--verbose\n--no-session-persistence\n--safe-mode\n";
        assert_eq!(logs, [argv, "", "", ""]);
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
}
