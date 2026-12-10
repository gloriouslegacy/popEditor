// ai auth cli_login 테스트(cli_login.rs 의 `mod tests`). 가짜 CLI 는 platform `write_fake_cli`(Linux 만, Windows 는 단계 7 .cmd 판).
use super::super::super::exec;
use super::super::cli_logout::{logout, logout_with};
use super::super::cli_plan::{code_example, conn_error, find_url, login_command};
use super::super::cli_plan::{provider, Plan, ARGS};
use super::{Action, Event, Sessions};
use crate::error::{self, AppError, ErrorCode};
use crate::platform;
use popeditor_core::limits;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

type Log = Arc<Mutex<Vec<Event>>>;

/// 테스트마다 자기 폴더에 가짜 CLI 를 쓴다. 반환: (폴더, 실행 파일). sh 를 못 쓰는 OS 면 None(Windows 미수행, 단계 7).
fn fake(tag: &str, body: impl Fn(&Path) -> String) -> Option<(PathBuf, PathBuf)> {
    if !platform::fake_cli_supported() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("popeditor-login-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create dir");
    let cli = platform::write_fake_cli(&dir, "cli", &body(&dir));
    // 방금 쓴 파일의 fd 가 다른 테스트 스레드의 fork 에 상속된 틈(ETXTBSY)을 기다린다(fake_cli::write 와 같은 한계).
    thread::sleep(Duration::from_millis(100));
    Some((dir, cli))
}

/// 폴더 안 파일의 sh 따옴표 경로(세션 작업 폴더는 임시 폴더라 기록은 절대 경로로).
fn at(dir: &Path, file: &str) -> String {
    format!("'{}'", dir.join(file).display())
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// 자기 pid 와 손자 `sleep 600` pid 를 적고 손자를 기다린다.
fn tree(dir: &Path) -> String {
    let (c, g) = (at(dir, "child.pid"), at(dir, "gc.pid"));
    format!("echo $$ > {c}\nsleep 600 &\necho $! > {g}\nwait")
}

fn plan(conn: &str, cli: &Path) -> Plan {
    Plan::find(conn, |_| Some(cli.to_path_buf())).expect("plan")
}

fn start(sessions: &Sessions, plan: Plan, action: Action) -> Log {
    let log = Log::default();
    let sink = Arc::clone(&log);
    let emit = move |e: Event| sink.lock().expect("events").push(e);
    sessions.start_with(plan, action, Arc::new(emit));
    log
}

/// 끝 이벤트(Url 아닌 것)가 오거나 `within` 이 지나면 모은 이벤트를 돌려준다.
fn wait_end(log: &Log, within: Duration) -> Vec<Event> {
    let start = Instant::now();
    loop {
        let events = log.lock().expect("events");
        if events.last().is_some_and(|e| !matches!(e, Event::Url(_))) || start.elapsed() >= within {
            drop(events);
            return std::mem::take(&mut *log.lock().expect("events"));
        }
        drop(events);
        thread::sleep(Duration::from_millis(10));
    }
}

fn read(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap_or_default()
}

/// `cond` 가 참이 될 때까지 최대 `within` 기다린다.
fn until(within: Duration, cond: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if cond() {
            return true;
        }
        if start.elapsed() >= within {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// /proc 에 있고 좀비(Z)가 아니면 살아 있다.
fn alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
        !s.rsplit_once(") ")
            .is_some_and(|(_, st)| st.starts_with('Z'))
    })
}

/// 가짜 CLI 가 적은 (자식, 손자) pid.
fn pids(dir: &Path) -> (u32, u32) {
    let pid = |f: &str| read(dir, f).trim().parse::<u32>().ok();
    let both = || pid("child.pid").zip(pid("gc.pid"));
    let ready = until(Duration::from_secs(5), || both().is_some());
    assert!(ready, "pids written");
    both().expect("pids")
}

fn gone(pids: &[u32], within: Duration) -> bool {
    until(within, || !pids.iter().any(|p| alive(*p)))
}

/// T12.4: 마감(테스트는 1초)을 넘기면 트리를 죽이고 `Expired`(→ 로그인 필요), 프로세스 0개.
#[test]
fn t12_4_deadline_kills_tree_and_expires() {
    let Some((dir, cli)) = fake("deadline", tree) else {
        return;
    };
    let mut p = plan("claude", &cli);
    p.login_deadline = Duration::from_secs(1);
    let sessions = Sessions::default();
    let log = start(&sessions, p, Action::Login);
    let (child, gc) = pids(&dir);
    let events = wait_end(&log, Duration::from_secs(5));
    let left = !gone(&[child, gc], Duration::from_secs(1));
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(events, [Event::Expired]);
    assert!(!left, "child {child} or grandchild {gc} left");
}

/// T12.4: 취소하면 1초 안에 돌아오고 자식·손자 모두 남지 않는다.
#[test]
fn t12_4_cancel_kills_tree_within_a_second() {
    let Some((dir, cli)) = fake("cancel", tree) else {
        return;
    };
    let sessions = Sessions::default();
    let log = start(&sessions, plan("claude", &cli), Action::Login);
    let (child, gc) = pids(&dir);
    let t = Instant::now();
    sessions.cancel("claude");
    let returned = t.elapsed();
    let left = Duration::from_secs(1).saturating_sub(t.elapsed());
    let all_gone = gone(&[child, gc], left);
    let events = wait_end(&log, Duration::from_secs(1));
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert!(returned < Duration::from_secs(1), "took {returned:?}");
    assert!(all_gone, "child {child} or grandchild {gc} left");
    assert_eq!(events, [Event::Cancelled]);
}

/// 앱 종료 정리: 남은 세션 모두 트리 종료.
#[test]
fn cancel_all_ends_every_session() {
    let (Some((d1, c1)), Some((d2, c2))) = (fake("all-claude", tree), fake("all-codex", tree))
    else {
        return;
    };
    let sessions = Sessions::default();
    let l1 = start(&sessions, plan("claude", &c1), Action::Login);
    let l2 = start(&sessions, plan("codex", &c2), Action::Login);
    let ((a, b), (c, d)) = (pids(&d1), pids(&d2));
    sessions.cancel_all();
    let all_gone = gone(&[a, b, c, d], Duration::from_secs(1));
    let second = Duration::from_secs(1);
    let events = (wait_end(&l1, second), wait_end(&l2, second));
    std::fs::remove_dir_all(&d1).expect("cleanup");
    std::fs::remove_dir_all(&d2).expect("cleanup");

    assert!(all_gone, "processes left");
    assert_eq!(events, (vec![Event::Cancelled], vec![Event::Cancelled]));
}

#[test]
fn second_start_while_running_spawns_nothing() {
    let body = |d: &Path| format!("echo x >> {}\nsleep 600", at(d, "starts.log"));
    let Some((dir, cli)) = fake("twice", body) else {
        return;
    };
    let sessions = Sessions::default();
    let first = start(&sessions, plan("claude", &cli), Action::Login);
    let started = || !read(&dir, "starts.log").is_empty();
    assert!(until(Duration::from_secs(5), started));
    let second = start(&sessions, plan("claude", &cli), Action::Login);
    thread::sleep(Duration::from_millis(300));
    let starts = read(&dir, "starts.log");
    sessions.cancel("claude");
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(starts, "x\n");
    assert_eq!(wait_end(&first, Duration::from_secs(1)), [Event::Cancelled]);
    assert!(second.lock().expect("events").is_empty());
}

fn printf_lines(lines: &[&str], tail: &str) -> String {
    let quoted: Vec<_> = lines.iter().map(|l| quote(l)).collect();
    format!("printf '%s\\n' {}\n{tail}", quoted.join(" "))
}

/// 허용 밖·http·긴 주소·대소문자 변형·userinfo 는 건너뛰고 첫 허용 주소 하나만 이벤트·보관(도는 동안만), Debug 에 주소 없음.
#[test]
fn first_allowed_url_only_is_sent_and_kept() {
    let long = format!("https://claude.ai/{}", "a".repeat(url_max()));
    let good = "https://claude.ai/oauth/authorize?code=true&state=s1";
    let visit = format!("If the browser didn't open, visit: {good}");
    let lines = [
        "Opening browser to sign in…",
        "http://claude.ai/oauth/plain",
        "https://evil.example/oauth",
        "https://CLAUDE.AI/oauth",
        "https://claude.ai@evil.example/oauth",
        &long,
        &visit,
        "https://claude.com/second",
    ];
    let Some((dir, cli)) = fake("url", |_| printf_lines(&lines, "sleep 600")) else {
        return;
    };
    let sessions = Sessions::default();
    let log = start(&sessions, plan("claude", &cli), Action::Login);
    until(Duration::from_secs(5), || sessions.url("claude").is_some());
    let running = sessions.url("claude");
    sessions.cancel("claude");
    let events = wait_end(&log, Duration::from_secs(1));
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(running.as_deref(), Some(good));
    assert_eq!(events, [Event::Url(good.to_owned()), Event::Cancelled]);
    assert_eq!(format!("{events:?}"), "[Url(..), Cancelled]");
    assert_eq!(sessions.url("claude"), None);
}

/// 자식이 끝난 뒤(SETTLE 이 지나) 손자가 늦게 찍은 주소는 끝 이벤트 뒤라 보내지 않고, 끝난 세션의 url() 은 None.
#[test]
fn no_url_after_end_event_and_ended_session_has_no_url() {
    let late = "https://claude.ai/oauth/late";
    let body = |_: &Path| format!("(sleep 1.5; echo {late}) &\nexit 0");
    let Some((dir, cli)) = fake("late-url", body) else {
        return;
    };
    let sessions = Sessions::default();
    let log = start(&sessions, plan("claude", &cli), Action::Login);
    let events = wait_end(&log, Duration::from_secs(5));
    thread::sleep(Duration::from_secs(2));
    let after = std::mem::take(&mut *log.lock().expect("events"));
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(events, [Event::Finished]);
    assert_eq!(after, []);
    assert_eq!(sessions.url("claude"), None);
}

/// 허용 주소가 없으면 이벤트·보관 없음. 종료 코드 0 아님 → Failed.
#[test]
fn no_allowed_url_sends_nothing_and_nonzero_exit_fails() {
    let long = format!("https://claude.ai/{}", "a".repeat(url_max()));
    let lines = ["http://claude.ai/x", "https://evil.example/x", &long];
    let Some((dir, cli)) = fake("nourl", |_| printf_lines(&lines, "exit 1")) else {
        return;
    };
    let sessions = Sessions::default();
    let log = start(&sessions, plan("claude", &cli), Action::Login);
    let events = wait_end(&log, Duration::from_secs(5));
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(events, [Event::Failed]);
    assert_eq!(sessions.url("claude"), None);
}

fn url_max() -> usize {
    limits::get().link_url_max_bytes
}

#[test]
fn find_url_length_cap_and_hosts_per_cli() {
    let at_cap = format!("https://claude.ai/{}", "a".repeat(url_max() - 18));
    let over = format!("{at_cap}a");
    let line = "https://claude.com/cai/oauth/authorize?x=1";
    assert_eq!(find_url("claude", &at_cap), Some(at_cap.as_str()));
    assert_eq!(find_url("claude", &over), None);
    assert_eq!(find_url("claude", line), Some(line));
    assert_eq!(find_url("codex", line), None);
}

/// 코드: 1~2048자·공백·제어 문자 없음만 stdin 에 `code\n`(여러 번), 코드는 오류 문구·로그 원인에 없다.
#[test]
fn code_goes_to_stdin_and_never_into_errors() {
    let body = |d: &Path| format!("cat > {}", at(d, "stdin.log"));
    let Some((dir, cli)) = fake("code", body) else {
        return;
    };
    let sessions = Sessions::default();
    let log = start(&sessions, plan("claude", &cli), Action::Login);
    let code_max = limits::get().cli_login_code_max_chars;
    let big = "x".repeat(code_max);
    let first = || sessions.code("claude", "abc-123").is_ok();
    assert!(until(Duration::from_secs(5), first));
    assert_eq!(sessions.code("claude", "XYZ"), Ok(()));
    assert_eq!(sessions.code("claude", &big), Ok(()));
    let expected = format!("abc-123\nXYZ\n{big}\n");
    let fed = until(Duration::from_secs(5), || {
        read(&dir, "stdin.log") == expected
    });

    let example = code_example();
    let params = [("field", "loginCode"), ("example", example.as_str())];
    let format = AppError::new(ErrorCode::Format, &params);
    let too_long = format!("SECRET{}", "x".repeat(code_max));
    let mut errors = Vec::new();
    for bad in ["", "SECRET a", "SECRET\ta", "SECRET\u{7}", &too_long] {
        let e = sessions.code("claude", bad).expect_err("rejected");
        assert_eq!(e, format);
        errors.push(e);
    }
    sessions.cancel("claude");
    let after = sessions.code("claude", "SECRET-1").expect_err("no session");
    let events = wait_end(&log, Duration::from_secs(1));
    let got = read(&dir, "stdin.log");
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert!(fed, "stdin got {got:?}");
    assert_eq!(events, [Event::Cancelled]);
    assert_eq!(after, AppError::new(ErrorCode::Login, &provider("claude")));
    errors.push(after);
    for e in &errors {
        let text = format!("{} {}", e.message(), e.for_log());
        assert!(!text.contains("SECRET"), "code leaked: {text}");
    }
}

/// stdin 을 읽지 않는 CLI: 세션당 쓰기 횟수·누적 바이트 상한에서 E_LOGIN 으로 거부, cancel 은 1초 안에 끝난다.
#[test]
fn code_writes_are_capped_and_cancel_is_quick_when_cli_ignores_stdin() {
    let (Some((d1, c1)), Some((d2, c2))) = (fake("cap-count", tree), fake("cap-bytes", tree))
    else {
        return;
    };
    let sessions = Sessions::default();
    let l1 = start(&sessions, plan("claude", &c1), Action::Login);
    let l2 = start(&sessions, plan("codex", &c2), Action::Login);
    let max = limits::get().cli_login_code_max_chars;
    let (ascii, wide) = ("x".repeat(max), "\u{1D4B3}".repeat(max));
    let ready = |conn| until(Duration::from_secs(5), || sessions.code(conn, "a").is_ok());
    assert!(ready("claude") && ready("codex"));
    let writes = limits::get().cli_login_code_max_writes;
    let counted: Vec<_> = (1..writes)
        .map(|_| sessions.code("claude", &ascii))
        .collect();
    let over_count = sessions.code("claude", &ascii);
    let bytes = [sessions.code("codex", &wide), sessions.code("codex", &wide)];
    let (pc, pg) = (pids(&d1), pids(&d2));
    let t = Instant::now();
    sessions.cancel_all();
    let took = t.elapsed();
    let all_gone = gone(&[pc.0, pc.1, pg.0, pg.1], Duration::from_secs(1));
    let second = Duration::from_secs(1);
    let events = (wait_end(&l1, second), wait_end(&l2, second));
    std::fs::remove_dir_all(&d1).expect("cleanup");
    std::fs::remove_dir_all(&d2).expect("cleanup");

    assert!(counted.iter().all(Result::is_ok), "{counted:?}");
    let login = |conn| AppError::new(ErrorCode::Login, &provider(conn));
    assert_eq!(over_count, Err(login("claude")));
    let want = format!("login code cap reached conn=claude writes={writes}");
    assert_eq!(over_count.unwrap_err().cause(), Some(want.as_str()));
    // 4바이트 문자는 횟수보다 누적 바이트 상한에 먼저 걸린다.
    assert_eq!(bytes, [Ok(()), Err(login("codex"))]);
    assert!(took < Duration::from_secs(1), "took {took:?}");
    assert!(all_gone, "processes left");
    assert_eq!(events, (vec![Event::Cancelled], vec![Event::Cancelled]));
}

/// 자식 env 는 exec 와 같은 `base_command` 정리(키 env 지움·넣지 않음, 계정 토큰 유지), 인자는 고정.
#[test]
fn login_command_shares_exec_env_cleanup_and_fixed_args() {
    let cwd = std::env::temp_dir();
    let program = cwd.join("cli");
    let cmd = login_command(&plan("claude", &program), &cwd);
    let base = exec::base_command(&program, &cwd);
    let removed = |name: &OsStr| cmd.get_envs().any(|(k, v)| k == name && v.is_none());

    assert!(base.get_envs().all(|(k, v)| v.is_none() && removed(k)));
    let keys = [
        "ANTHROPIC_API_KEY",
        "OPENAI_API_KEY",
        "GEMINI_API_KEY",
        "CODEX_API_KEY",
    ];
    for key in keys {
        assert!(removed(OsStr::new(key)), "{key} not removed");
    }
    assert!(!cmd.get_envs().any(|(k, _)| k == "CLAUDE_CODE_OAUTH_TOKEN"));
    assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["auth", "login"]);
    assert_eq!(cmd.get_current_dir(), Some(cwd.as_path()));
}

#[test]
fn args_are_fixed_without_options_and_agy_has_none() {
    let table: Vec<_> = ARGS.iter().map(|a| (a.0, a.1, a.2)).collect();
    let expected: [(&str, &[&str], &[&str]); 2] = [
        ("claude", &["auth", "login"], &["auth", "logout"]),
        ("codex", &["login"], &["logout"]),
    ];
    assert_eq!(table, expected);
    let mut all = ARGS.iter().flat_map(|a| a.1.iter().chain(a.2));
    assert!(all.all(|s| !s.starts_with('-')));
}

#[test]
fn relogin_runs_logout_then_login() {
    let body = |d: &Path| format!("echo \"$*\" >> {}\nexit 0", at(d, "calls.log"));
    let Some((dir, cli)) = fake("relogin", body) else {
        return;
    };
    let log = start(&Sessions::default(), plan("claude", &cli), Action::Relogin);
    let events = wait_end(&log, Duration::from_secs(5));
    let calls = read(&dir, "calls.log");
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(events, [Event::Finished]);
    assert_eq!(calls, "auth logout\nauth login\n");
}

#[test]
fn relogin_stops_when_logout_fails() {
    let body = |d: &Path| {
        let calls = at(d, "calls.log");
        format!("echo \"$*\" >> {calls}\n[ \"$2\" = logout ] && exit 3\nexit 0")
    };
    let Some((dir, cli)) = fake("relogin-fail", body) else {
        return;
    };
    let log = start(&Sessions::default(), plan("claude", &cli), Action::Relogin);
    let events = wait_end(&log, Duration::from_secs(5));
    let calls = read(&dir, "calls.log");
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(events, [Event::Failed]);
    assert_eq!(calls, "auth logout\n");
}

/// T12.15 백엔드 몫: 로그아웃 고정 인자·종료 코드 판정·마감(기본 30초, 테스트는 1초) 뒤 프로세스 0개.
#[test]
fn logout_fixed_args_exit_code_and_deadline() {
    let ok = |d: &Path| format!("printf '%s\\n' \"$@\" > {}\nexit 0", at(d, "argv.log"));
    let (Some((d1, ok_cli)), Some((d2, bad_cli)), Some((d3, slow_cli))) = (
        fake("logout-ok", ok),
        fake("logout-bad", |_| "exit 1".to_owned()),
        fake("logout-slow", tree),
    ) else {
        return;
    };
    let defaults = plan("codex", &ok_cli);
    let ok_result = logout_with(&plan("claude", &ok_cli));
    let argv = read(&d1, "argv.log");
    let bad_result = logout_with(&plan("claude", &bad_cli));
    let mut slow = plan("claude", &slow_cli);
    slow.logout_deadline = Duration::from_secs(1);
    let t = Instant::now();
    let slow_result = logout_with(&slow);
    let took = t.elapsed();
    let (child, gc) = pids(&d3);
    let all_gone = gone(&[child, gc], Duration::from_secs(1));
    for d in [&d1, &d2, &d3] {
        std::fs::remove_dir_all(d).expect("cleanup");
    }

    let deadlines = (defaults.login_deadline, defaults.logout_deadline);
    let spec = (Duration::from_secs(600), Duration::from_secs(30));
    assert_eq!(deadlines, spec);
    assert_eq!((ok_result, argv.as_str()), (Ok(()), "auth\nlogout\n"));
    // F12: 마감 초과·0 아닌 종료 → E_LOGIN + 카드 문구 키(원인은 로그용 cause 에만).
    let params = [provider("claude")[0], ("card", "L_AI_LOGOUT_FAILED")];
    let failed = AppError::new(ErrorCode::Login, &params);
    let (bad, slow) = (
        bad_result.expect_err("exit 1"),
        slow_result.expect_err("deadline"),
    );
    assert_eq!((&bad, &slow), (&failed, &failed));
    assert_eq!(bad.cause(), Some("cli logout exit=Some(1)"));
    assert_eq!(slow.cause(), Some("cli logout deadline exceeded"));
    let card = error::text("L_AI_LOGOUT_FAILED");
    assert_eq!(card, "로그아웃하지 못했습니다. 다시 시도하세요");
    assert!(took < Duration::from_secs(3), "took {took:?}");
    assert!(all_gone, "child {child} or grandchild {gc} left");
}

/// 로그인 버튼이 없는 연결(agy·키 연결·모르는 id)은 실행 파일을 찾기 전에 E_FORMAT.
#[test]
fn entry_points_reject_connections_without_cli_login() {
    let sessions = Sessions::default();
    for conn in ["agy", "anthropic", "chatgpt", ""] {
        let started = sessions.start(conn, Action::Login, |_| {});
        assert_eq!(started, Err(conn_error()));
        assert_eq!(logout(conn), Err(conn_error()));
        assert_eq!(sessions.code(conn, "abc"), Err(conn_error()));
    }
    sessions.cancel("agy");
    assert_eq!(sessions.url("agy"), None);
}
