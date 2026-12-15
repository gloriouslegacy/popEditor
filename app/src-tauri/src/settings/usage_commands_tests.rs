// 사용량 조회 명령 테스트(usage_commands.rs 의 `mod tests`): T13.10 E_FORMAT·원문 노출 없음, T13.12 끔 → CLI 실행 0회,
// T13.6 생성 중 미룸·앱 종료 뒤 프로세스 0개. 가짜 CLI 만 쓴다(sh 를 못 쓰는 OS 는 단계 7).
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::TimeZone;
use serde_json::json;

use super::super::login_session::Turn;
use super::*;
use crate::ai::fake_cli::{ok, tree, write};
use crate::ai::usage::Reading;
use crate::ai::{Login, Plan};

const MIN: i64 = 60;

/// 실행마다 `runs` 에 한 줄 남기는 가짜 claude 와 그것만 실행하는 캐시.
struct Fixture {
    dir: PathBuf,
    clock: Arc<AtomicI64>,
    cache: UsageCache,
    prefs: Prefs,
}

impl Fixture {
    fn new(tag: &str, action: &str) -> Option<Self> {
        let action = format!("echo run >> \"$(dirname \"$0\")/runs\"\n{action}");
        let dir = write(tag, "claude", &action)?;
        let clock = Arc::new(AtomicI64::new(0));
        let now = Arc::clone(&clock);
        let cache =
            UsageCache::fake(dir.clone(), move || at(now.load(Ordering::SeqCst))).cli_only();
        Some(Self {
            dir,
            clock,
            cache,
            prefs: default_prefs(),
        })
    }

    fn read(&self, id: &str, busy: bool) -> Value {
        self.read_with(&self.prefs, Some(&rows(Login::LoggedIn)), id, busy)
    }

    fn read_with(&self, prefs: &Prefs, rows: Option<&[StatusRow]>, id: &str, busy: bool) -> Value {
        let prefs = || prefs.clone();
        json(&read(&self.cache, prefs, rows, busy, conn(id), true))
    }

    fn runs(&self) -> usize {
        std::fs::read_to_string(self.dir.join("runs")).map_or(0, |s| s.lines().count())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.dir) {
            eprintln!("test dir cleanup failed {}: {e}", self.dir.display());
        }
    }
}

/// 없는 폴더에서 읽어 기본값이다(읽기는 파일을 만들지 않음).
fn default_prefs() -> Prefs {
    SettingsStore::load(&std::env::temp_dir().join("popeditor-no-settings")).get()
}

fn at(secs: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(1_900_000_000 + secs, 0).unwrap()
}

fn json(row: &UsageRow) -> Value {
    serde_json::to_value(row).expect("serializable")
}

fn conn(id: &str) -> &'static Conn {
    from_args(&json!(id), &json!(true)).expect("known").0
}

fn rows(login: Login) -> Vec<StatusRow> {
    let row = |id| StatusRow {
        id,
        installed: true,
        login,
        plan: Plan::Paid,
        image_input: true,
    };
    ["claude", "codex", "agy"].map(row).to_vec()
}

fn no_value(id: &str, error: Value, deferred: bool) -> Value {
    json!({ "provider": id, "windows": [], "plan": null, "fetchedAt": null,
        "error": error, "deferred": deferred, "hidden": false })
}

/// 계정·경로가 섞이고 창 순서가 뒤바뀐 CLI 출력.
fn output() -> String {
    let limit = |kind: &str, percent: f64, model: Value| {
        json!({ "kind": kind, "percent": percent, "resets_at": "2030-06-01T00:00:00.5+00:00",
            "scope": { "model": { "display_name": model } } })
    };
    ok(&json!([
        { "type": "system", "cwd": "/home/secret-user/work", "account": "leak@example.com" },
        { "type": "result", "result": "RAW-MARKER", "usage_report": { "rate_limits": { "limits": [
            limit("weekly_scoped", 3.0, json!("Nova")),
            limit("weekly_all", 92.4, Value::Null),
            limit("session", 9.0, Value::Null),
        ] } } },
    ])
    .to_string())
}

#[test]
fn t13_10_unknown_provider_and_wrong_types_are_format_errors() {
    for id in ["claude", "codex", "agy", "openrouter"] {
        let (conn, force) = from_args(&json!(id), &json!(false)).expect("known");
        assert_eq!((conn.id, force), (id, false));
    }
    for bad in [
        json!("chatgpt"),
        json!("anthropic"),
        json!("Claude"),
        json!(""),
        json!(1),
        json!(["claude"]),
        Value::Null,
    ] {
        let got = from_args(&bad, &json!(true)).map(|(c, _)| c.id);
        assert_eq!(got, Err(format_error("provider", "claude")), "{bad}");
    }
    for bad in [json!("true"), json!(1), Value::Null] {
        let got = from_args(&json!("claude"), &bad).map(|(c, _)| c.id);
        assert_eq!(got, Err(format_error("force", "true")), "{bad}");
    }
}

/// 기대값과 통째로 비교하므로 출력 원문(계정·경로)이 섞이면 실패한다.
#[test]
fn t13_10_row_has_ordered_windows_and_no_raw_output() {
    let Some(f) = Fixture::new("usage-cmd-row", &output()) else {
        return;
    };
    let window = |kind: &str, model: Value, percent: f64| {
        json!({ "kind": kind, "model": model, "usedPercent": percent,
            "resetsAt": "2030-06-01T00:00:00Z", "used": null, "limit": null })
    };
    let expected = json!({
        "provider": "claude",
        "windows": [
            window("fiveHour", Value::Null, 9.0),
            window("weekly", Value::Null, 92.4),
            window("modelWeekly", json!("Nova"), 3.0),
        ],
        "plan": null,
        "fetchedAt": "2030-03-17T17:46:40Z",
        "error": null,
        "deferred": false,
        "hidden": false,
    });
    assert_eq!(f.read("claude", false), expected);
}

#[test]
fn t13_10_unreadable_output_is_failed_without_raw_text() {
    let Some(f) = Fixture::new("usage-cmd-bad", &ok("leak@example.com /home/secret-user")) else {
        return;
    };
    let failed = no_value("claude", json!("failed"), false);
    assert_eq!(f.read("claude", false), failed);
}

#[test]
fn t13_12_off_disabled_or_not_connected_runs_no_cli() {
    let Some(f) = Fixture::new("usage-cmd-off", &output()) else {
        return;
    };
    let (mut off, mut disabled) = (f.prefs.clone(), f.prefs.clone());
    off.usage.sub_usage = false;
    disabled.disabled.push("claude".to_owned());
    let connected = rows(Login::LoggedIn);
    let logged_out = rows(Login::LoggedOut);
    for busy in [false, true] {
        for (prefs, rows) in [
            (&off, Some(&connected[..])),
            (&disabled, Some(&connected[..])),
            (&f.prefs, Some(&logged_out[..])),
            (&f.prefs, None),
        ] {
            let got = f.read_with(prefs, rows, "claude", busy);
            assert_eq!(got, no_value("claude", Value::Null, false));
        }
    }
    assert_eq!(f.runs(), 0);

    let openrouter = f.read_with(&off, Some(&connected), "openrouter", false);
    let failed = no_value("openrouter", json!("failed"), false);
    assert_eq!(openrouter, failed, "구독 스위치와 무관");
    f.read("claude", false);
    assert_eq!(f.runs(), 1, "켜져 있고 연결됨이면 실행");
}

#[test]
fn connections_without_a_source_are_failed() {
    let Some(f) = Fixture::new("usage-cmd-none", &output()) else {
        return;
    };
    for id in ["codex", "agy", "openrouter"] {
        let failed = no_value(id, json!("failed"), false);
        assert_eq!(
            [f.read(id, false), f.read(id, true)],
            [failed.clone(), failed]
        );
    }
}

#[test]
fn t13_6_busy_defers_with_the_kept_value_and_runs_no_cli() {
    let Some(f) = Fixture::new("usage-cmd-busy", &output()) else {
        return;
    };
    let nothing_yet = no_value("claude", Value::Null, true);
    assert_eq!(f.read("claude", true), nothing_yet);
    assert_eq!(f.runs(), 0);

    let mut first = f.read("claude", false);
    f.clock.store(10 * MIN, Ordering::SeqCst);
    let kept = f.read("claude", true);
    first["deferred"] = json!(true);
    assert_eq!(kept, first);

    f.clock.store(31 * MIN, Ordering::SeqCst);
    assert_eq!(f.read("claude", true), nothing_yet, "옛 값 시간이 지남");
    assert_eq!(f.runs(), 1);

    assert_eq!(f.read("claude", false)["deferred"], json!(false));
    assert_eq!(f.runs(), 2, "끝난 뒤 다시 물으면 조회");
}

/// T13.3·T13.6: 생성·로그인 중에도 Codex 토큰 조회는 바로 하고, API 키 로그인은 창·오류 없이 숨김이다.
#[test]
fn t13_6_busy_still_reads_codex_tokens_and_api_key_login_is_hidden() {
    let ask = |api_key| {
        let cache = UsageCache::fake_codex(api_key, || at(0));
        let rows = rows(Login::LoggedIn);
        json(&read(
            &cache,
            default_prefs,
            Some(&rows),
            true,
            conn("codex"),
            true,
        ))
    };
    let mut value = no_value("codex", Value::Null, false);
    value["fetchedAt"] = json!("2030-03-17T17:46:40Z");
    let mut hidden = value.clone();
    hidden["hidden"] = json!(true);
    value["windows"] = json!([{ "kind": "weekly", "model": null, "usedPercent": 40.0,
        "resetsAt": null, "used": null, "limit": null }]);
    assert_eq!(ask(false), value);
    assert_eq!(ask(true), hidden);
}

/// 손자 pid 는 /proc 로 본다(`write` 가 Some 인 OS 에만 있음).
#[test]
fn t13_6_exit_kills_the_running_cli_and_deferred_read_does_not_wait_for_it() {
    let pid_file =
        std::env::temp_dir().join(format!("popeditor-usage-cmd-{}.pid", std::process::id()));
    let Some(f) = Fixture::new("usage-cmd-exit", &tree(&pid_file)) else {
        return;
    };
    let (asked, pid) = std::thread::scope(|s| {
        let asking = s.spawn(|| f.read("claude", false));
        until(|| pid_file.is_file());
        let pid = std::fs::read_to_string(&pid_file).expect("pid file");
        let running = alive(pid.trim());
        let meanwhile = f.read("claude", true);
        let still_running = alive(pid.trim());
        f.cache.cancel_all();
        assert!(running && still_running, "grandchild runs before exit");
        assert_eq!(meanwhile, no_value("claude", Value::Null, true));
        (asking.join().expect("request ends"), pid)
    });
    until(|| !alive(pid.trim()));
    std::fs::remove_file(&pid_file).expect("cleanup");

    let nothing = no_value("claude", Value::Null, false);
    assert_eq!([asked, f.read("claude", false)], [nothing.clone(), nothing]);
    assert_eq!(f.runs(), 1);
}

fn until(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        let waited = start.elapsed();
        assert!(waited < Duration::from_secs(8), "condition not met");
        std::thread::sleep(Duration::from_millis(5));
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
fn failure_kinds_map_to_error_codes_with_the_old_value() {
    let usage = |failure| Usage {
        windows: free_today().windows,
        plan: Some("plus".into()),
        fetched_at: Some(at(0)),
        failure,
        hidden: false,
    };
    for (failure, error) in [
        (None, None),
        (Some(Failure::Cancelled), None),
        (Some(Failure::Unauthorized), Some("denied")),
        (Some(Failure::RateLimited(Some(9))), Some("limited")),
        (Some(Failure::Timeout), Some("failed")),
        (Some(Failure::Missing), Some("failed")),
        (Some(Failure::TooLarge), Some("failed")),
        (Some(Failure::KeyStore), Some("failed")),
        (Some(Failure::KeyLocked), Some("keyLocked")),
    ] {
        let row = to_row("claude", Some((usage(failure), false)));
        assert_eq!(row.error, error, "{failure:?}");
        assert_eq!(row.windows[0].kind, "freeToday");
        assert_eq!(row.plan.as_deref(), Some("plus"));
    }
}

/// F13 Antigravity: 옛 버전·버전 모름은 `outdated`(화면이 업데이트 안내), 모델 실행 흔적은 `failed`.
#[test]
fn agy_outdated_has_its_own_error_and_model_ran_is_failed() {
    for (failure, error) in [
        (Failure::Outdated, "outdated"),
        (Failure::ModelRan, "failed"),
    ] {
        let usage = Usage {
            windows: Vec::new(),
            plan: None,
            fetched_at: None,
            failure: Some(failure),
            hidden: false,
        };
        let row = json(&to_row("agy", Some((usage, false))));
        assert_eq!(row, no_value("agy", json!(error), false), "{failure:?}");
    }
}

/// 오늘 무료 요청 20/50.
fn free_today() -> Reading {
    vec![UsageWindow {
        kind: WindowKind::FreeToday {
            used: 20,
            limit: 50,
        },
        used_percent: 40.0,
        resets_at: Some(at(60 * MIN)),
    }]
    .into()
}

/// T13.5: 요청 수, 키 잠김(보관 값이 있을 때와 없을 때), 키 없음.
#[test]
fn t13_5_openrouter_row_has_counts_key_locked_and_no_key() {
    let answers = Mutex::new(
        [
            Err(Failure::KeyLocked),
            Ok(free_today()),
            Err(Failure::KeyLocked),
            Err(Failure::KeyMissing),
        ]
        .into_iter(),
    );
    let fetch = move || answers.lock().unwrap().next().expect("planned fetch");
    let clock = Arc::new(AtomicI64::new(0));
    let now = Arc::clone(&clock);
    let cache =
        UsageCache::fake_source("openrouter", fetch, move || at(now.load(Ordering::SeqCst)));
    let ask = || {
        let row = read(&cache, default_prefs, None, true, conn("openrouter"), true);
        clock.fetch_add(MIN, Ordering::SeqCst);
        json(&row)
    };

    assert_eq!(ask(), no_value("openrouter", json!("keyLocked"), false));
    let value = json!({
        "provider": "openrouter",
        "windows": [{ "kind": "freeToday", "model": null, "usedPercent": 40.0,
            "resetsAt": "2030-03-17T18:46:40Z", "used": 20, "limit": 50 }],
        "plan": null,
        "fetchedAt": "2030-03-17T17:47:40Z",
        "error": null,
        "deferred": false,
        "hidden": false,
    });
    assert_eq!(ask(), value);
    assert_eq!(ask(), no_value("openrouter", json!("keyLocked"), false));
    assert_eq!(ask(), no_value("openrouter", Value::Null, false));
}

/// T13.8·T13.12: 설정을 읽은 뒤 값 버리기까지 끝나고서야 조회가 시작돼도 값을 남기지 않는다.
#[test]
fn t13_12_turned_off_while_reading_returns_and_keeps_no_value() {
    let off: [fn(&mut Prefs); 2] = [
        |p| p.usage.sub_usage = false,
        |p| p.disabled.push("claude".to_owned()),
    ];
    for off in off {
        let prefs = Arc::new(Mutex::new(default_prefs()));
        let saved = Arc::clone(&prefs);
        let fetch = move || {
            off(&mut saved.lock().unwrap());
            Ok(free_today())
        };
        let cache = UsageCache::fake_source("claude", fetch, || at(0));
        let (get, rows) = (|| prefs.lock().unwrap().clone(), rows(Login::LoggedIn));
        let row = read(&cache, get, Some(&rows), false, conn("claude"), false);
        assert_eq!(json(&row), no_value("claude", Value::Null, false));
        assert_eq!(cache.kept("claude").expect("source").fetched_at, None);
    }
}

#[test]
fn login_and_logout_make_the_slot_busy_until_released() {
    let logins = Logins::default();
    for turn in [Turn::Login("claude"), Turn::Logout] {
        assert!(!logins.busy());
        let held = logins.begin(turn, |_| Ok(())).expect("free slot");
        assert!(logins.busy());
        drop(held);
    }
    assert!(!logins.busy());
}
