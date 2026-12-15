use super::super::pkce;
use super::*;
use std::net::{IpAddr, TcpStream};
use std::sync::Arc;
use std::thread::JoinHandle;

struct Running {
    port: u16,
    state: String,
    cancel: Arc<AtomicBool>,
    done: JoinHandle<Result<Code, Fail>>,
}

fn start(shape: Shape, within: Duration) -> Running {
    let lb = bind(shape).expect("bind");
    let port = lb.port;
    let secret = pkce::state().expect("state");
    let state = secret.as_str().to_owned();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let deadline = Instant::now() + within;
    let done = thread::spawn(move || lb.wait(&secret, deadline, &flag));
    Running {
        port,
        state,
        cancel,
        done,
    }
}

fn start_chatgpt() -> Running {
    start(Shape::ChatGpt, Duration::from_secs(10))
}

fn send(ip: IpAddr, port: u16, raw: &[u8]) -> String {
    let mut s = TcpStream::connect((ip, port)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    s.write_all(raw).expect("write");
    let mut out = String::new();
    s.read_to_string(&mut out).expect("read response");
    out
}

fn get(port: u16, target: &str) -> String {
    let raw = format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    send(Ipv4Addr::LOCALHOST.into(), port, raw.as_bytes())
}

fn idle_conns(port: u16, n: usize) -> Vec<TcpStream> {
    (0..n)
        .map(|_| TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect idle"))
        .collect()
}

/// 응답 없이 닫히면(동시 상한 초과로 버려짐) None.
fn try_get(port: u16, target: &str) -> Option<String> {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    s.write_all(format!("GET {target} HTTP/1.1\r\n\r\n").as_bytes())
        .ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    (!out.is_empty()).then_some(out)
}

/// 버려지면 다시 보낸다. `within` 안에 응답을 받아야 한다.
fn get_within(port: u16, target: &str, within: Duration) -> String {
    let started = Instant::now();
    loop {
        if let Some(resp) = try_get(port, target) {
            return resp;
        }
        assert!(started.elapsed() < within, "no response in {within:?}");
        thread::sleep(Duration::from_millis(50));
    }
}

fn finish(run: Running) -> Result<Code, Fail> {
    run.done.join().expect("wait thread")
}

#[test]
fn callback_with_matching_state_returns_code() {
    let run = start_chatgpt();
    let resp = get(
        run.port,
        &format!("/auth/callback?code=ab%2Fc+d&state={}", run.state),
    );
    assert!(resp.starts_with("HTTP/1.1 200 OK\r\n"), "{resp}");
    for header in [
        "Cache-Control: no-store",
        "Content-Security-Policy: default-src 'none'",
        "Referrer-Policy: no-referrer",
        "X-Content-Type-Options: nosniff",
        "Content-Type: text/html; charset=utf-8",
    ] {
        assert!(resp.contains(&format!("\r\n{header}\r\n")), "{resp}");
    }
    assert!(resp.contains("이 창은 닫아도 됩니다"), "{resp}");
    let code = finish(run).expect("code");
    assert_eq!(code.as_str(), "ab/c d");
    assert_eq!(format!("{code:?}"), "Code(..)");
}

#[test]
fn forged_callbacks_get_404_then_real_callback_succeeds() {
    let run = start_chatgpt();
    let s = &run.state;
    let wrong = "AAAAAAAAAAAAAAAAAAAAAA";
    for query in [
        "code=abc".to_owned(),
        format!("code=abc&state={wrong}"),
        format!("error=access_denied&state={wrong}"),
        "error=access_denied".to_owned(),
        format!("code=a%zz&state={s}"),
        format!("code=a%2&state={s}"),
        format!("code=%ff&state={s}"),
        format!("code=a&state={s}&state={s}"),
        format!("st%zzate={s}&code=a"),
    ] {
        let resp = get(run.port, &format!("/auth/callback?{query}"));
        assert!(resp.starts_with("HTTP/1.1 404 Not Found\r\n"), "{resp}");
    }
    get(run.port, &format!("/auth/callback?code=real&state={s}"));
    assert_eq!(finish(run).expect("code").as_str(), "real");
}

#[test]
fn missing_or_empty_code_fails() {
    for code in ["", "&code="] {
        let run = start_chatgpt();
        get(
            run.port,
            &format!("/auth/callback?state={}{code}", run.state),
        );
        assert_eq!(finish(run).unwrap_err(), Fail::NoCode);
    }
}

#[test]
fn access_denied_is_quiet_and_other_error_is_refused() {
    let run = start_chatgpt();
    get(
        run.port,
        &format!("/auth/callback?error=access_denied&state={}", run.state),
    );
    assert_eq!(finish(run).unwrap_err(), Fail::Denied);
    let run = start_chatgpt();
    get(
        run.port,
        &format!("/auth/callback?error=server_error&state={}", run.state),
    );
    assert_eq!(finish(run).unwrap_err(), Fail::Refused);
}

#[test]
fn other_paths_get_404_then_callback_succeeds() {
    let run = start_chatgpt();
    for target in ["/favicon.ico", "/auth/callbackx?code=a", "/"] {
        let resp = get(run.port, target);
        assert!(
            resp.starts_with("HTTP/1.1 404 Not Found\r\n"),
            "{target}: {resp}"
        );
        assert!(resp.contains("Cache-Control: no-store"), "{resp}");
    }
    let post = format!(
        "POST /auth/callback?code=a&state={} HTTP/1.1\r\n\r\n",
        run.state
    );
    let resp = send(Ipv4Addr::LOCALHOST.into(), run.port, post.as_bytes());
    assert!(resp.starts_with("HTTP/1.1 404"), "{resp}");
    get(
        run.port,
        &format!("/auth/callback?state={}&code=ok", run.state),
    );
    assert_eq!(finish(run).expect("code").as_str(), "ok");
}

#[test]
fn oversized_head_closes_that_connection_and_keeps_waiting() {
    let run = start_chatgpt();
    let mut big = format!(
        "GET /auth/callback?code=x&state={} HTTP/1.1\r\nX: ",
        run.state
    )
    .into_bytes();
    big.resize(MAX_HEAD + 100, b'a');
    big.extend_from_slice(b"\r\n\r\n");
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, run.port)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    let _ = s.write_all(&big);
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    assert!(out.is_empty(), "no response for oversized head");
    get(
        run.port,
        &format!("/auth/callback?code=next&state={}", run.state),
    );
    assert_eq!(finish(run).expect("code").as_str(), "next");
}

#[test]
fn silent_connections_do_not_block_callback() {
    let run = start_chatgpt();
    let _idle: Vec<TcpStream> = (0..5)
        .map(|_| TcpStream::connect((Ipv4Addr::LOCALHOST, run.port)).expect("connect idle"))
        .collect();
    let started = Instant::now();
    get(
        run.port,
        &format!("/auth/callback?code=c&state={}", run.state),
    );
    assert_eq!(finish(run).expect("code").as_str(), "c");
    let took = started.elapsed();
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[test]
fn flood_of_silent_connections_does_not_starve_callback() {
    let run = start_chatgpt();
    let started = Instant::now();
    let _idle = idle_conns(run.port, 60);
    let target = format!("/auth/callback?code=c&state={}", run.state);
    let resp = get_within(run.port, &target, Duration::from_secs(3));
    assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
    assert_eq!(finish(run).expect("code").as_str(), "c");
    let took = started.elapsed();
    assert!(took < Duration::from_secs(3), "{took:?}");
}

#[test]
fn connections_over_the_limit_are_closed() {
    let run = start_chatgpt();
    let _idle = idle_conns(run.port, MAX_CONNS);
    let over = try_get(
        run.port,
        &format!("/auth/callback?code=over&state={}", run.state),
    );
    assert!(over.is_none(), "{over:?}");
    let target = format!("/auth/callback?code=next&state={}", run.state);
    get_within(run.port, &target, Duration::from_secs(3));
    assert_eq!(finish(run).expect("code").as_str(), "next");
}

#[test]
fn cancel_stops_within_a_second_and_closes_port() {
    let run = start_chatgpt();
    let port = run.port;
    thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    run.cancel.store(true, Ordering::SeqCst);
    assert_eq!(finish(run).unwrap_err(), Fail::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(1));
    // 다른 테스트가 fork 한 자식이 exec 전까지 소켓 fd 를 잠깐 쥘 수 있어 몇 번 다시 본다.
    let closed = (0..20).any(|_| {
        thread::sleep(Duration::from_millis(50));
        TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err()
    });
    assert!(closed, "listener still accepts on port {port}");
}

#[test]
fn short_deadline_expires() {
    let started = Instant::now();
    let run = start(Shape::OpenRouter, Duration::from_millis(300));
    assert_eq!(finish(run).unwrap_err(), Fail::Expired);
    let took = started.elapsed();
    assert!(
        took >= Duration::from_millis(300) && took < Duration::from_secs(1),
        "{took:?}"
    );
}

#[test]
fn port_in_use_is_bind_failure() {
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("take port");
    let port = taken.local_addr().expect("addr").port();
    assert!(matches!(open(Shape::ChatGpt, port), Err(Fail::Bind)));
}

#[test]
fn redirect_urls_follow_each_shape() {
    let lb = bind(Shape::ChatGpt).expect("bind");
    assert_ne!(lb.port, 0);
    assert_eq!(
        lb.redirect_url(),
        format!("http://127.0.0.1:{}/auth/callback", lb.port)
    );
    let lb = bind(Shape::OpenRouter).expect("bind");
    assert_eq!(
        lb.redirect_url(),
        format!("http://localhost:{}/callback", lb.port)
    );
}

#[test]
fn openrouter_answers_on_ipv6_loopback_when_available() {
    if TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).is_err() {
        return;
    }
    let run = start(Shape::OpenRouter, Duration::from_secs(10));
    let raw = format!(
        "GET /callback?code=v6&state={} HTTP/1.1\r\nHost: localhost\r\n\r\n",
        run.state
    );
    let resp = send(Ipv6Addr::LOCALHOST.into(), run.port, raw.as_bytes());
    assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
    assert_eq!(finish(run).expect("code").as_str(), "v6");
}
