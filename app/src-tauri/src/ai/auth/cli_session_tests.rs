// ai auth cli_login 테스트 중 주소·이벤트 흐름(cli_login_tests.rs 의 `mod session`). 가짜 CLI·도우미는 cli_login_tests.rs.
use super::super::super::cli_plan::find_url;
use super::super::{Action, Event, Sessions};
use super::{fake, gone, pids, plan, quote, start, tree, until, wait_end, Log};
use popeditor_core::limits;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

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

/// 주소를 찍고 곧 `exit 0`: 세션이 맵에 남아 있어도 끝난 뒤 url() 은 None.
#[test]
fn finished_session_left_in_map_has_no_url() {
    let good = "https://claude.ai/oauth/authorize?state=done";
    let body = |_: &Path| format!("echo {}\nexit 0", quote(good));
    let Some((dir, cli)) = fake("finished-url", body) else {
        return;
    };
    let sessions = Sessions::default();
    let log = start(&sessions, plan("claude", &cli), Action::Login);
    let events = wait_end(&log, Duration::from_secs(5));
    std::fs::remove_dir_all(&dir).expect("cleanup");

    assert_eq!(events, [Event::Url(good.to_owned()), Event::Finished]);
    assert!(sessions.0.lock().expect("map").contains_key("claude"));
    assert_eq!(sessions.url("claude"), None);
}

/// 콜백은 세션 락 밖에서 불려 그 안에서 url()·cancel() 을 불러도 교착 없이 1초 안에 끝난다.
#[test]
fn callback_may_call_url_and_cancel_without_deadlock() {
    let good = "https://claude.ai/oauth/authorize?state=cb";
    let body = |d: &Path| format!("echo {}\n{}", quote(good), tree(d));
    let Some((dir, cli)) = fake("callback", body) else {
        return;
    };
    let sessions = Arc::new(Sessions::default());
    let (log, seen) = (Log::default(), Arc::new(Mutex::new(None)));
    let (s, sink, at_url) = (Arc::clone(&sessions), Arc::clone(&log), Arc::clone(&seen));
    let emit = move |e: Event| {
        if matches!(e, Event::Url(_)) {
            let url = s.url("claude");
            s.cancel("claude");
            *at_url.lock().expect("seen") = Some((url, Instant::now()));
        }
        sink.lock().expect("events").push(e);
    };
    sessions.start_with(plan("claude", &cli), Action::Login, Arc::new(emit));
    let (child, gc) = pids(&dir);
    let events = wait_end(&log, Duration::from_secs(5));
    let seen = seen.lock().expect("seen").take();
    let seen = seen.map(|(url, t)| (url, t.elapsed()));
    let all_gone = gone(&[child, gc], Duration::from_secs(1));
    std::fs::remove_dir_all(&dir).expect("cleanup");

    let (url, took) = seen.expect("callback ran");
    assert_eq!(url.as_deref(), Some(good));
    assert!(took < Duration::from_secs(1), "took {took:?}");
    assert_eq!(events, [Event::Url(good.to_owned()), Event::Cancelled]);
    assert!(all_gone, "child {child} or grandchild {gc} left");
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
