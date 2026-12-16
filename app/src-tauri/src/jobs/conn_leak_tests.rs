// T12.8 키 원문 노출 검사(conn_e2e_tests 의 `mod leak`): 키 표식을 읽을 수 있게 둔 채 연결 7종 생성·수정과 키를 오류 본문에
// 되돌려 주는 서버 실패를 돌려, 앱 로그(가림 전 원문)·이벤트 JSON(오류 params 포함)·HTTP 요청(인증 헤더 밖)·가짜 CLI 의
// argv·env·stdin 에 표식이 없는지 본다. 로거는 프로세스에 하나라 자식 프로세스에서 모은다. 자식은 exec 가 지우는 env 를
// 모두 키 표식으로 넣고 시작해, 지우기가 빠지면 가짜 CLI 의 env 기록에 남아 실패한다.
use super::*;

const LEAK_CHILD: &str = "POPEDITOR_TEST_P30A_LEAK_CHILD";
/// 가짜 CLI 를 못 쓰는 OS(Windows `.cmd` 판은 단계 7)에서 자식이 건너뛴 CLI 연결을 알리는 줄 머리.
const CLI_SKIPPED: &str = "leak-cli-skipped:";
/// 방언별 키 헤더(소문자). 요청에서 키는 이 머리 줄 하나에만 있어야 한다.
const KEY_HEADERS: [&str; 3] = ["x-api-key: ", "authorization: bearer ", "x-goog-api-key: "];

#[test]
fn t12_8_key_absent_from_logs_events_requests_and_cli() {
    let out = std::process::Command::new(std::env::current_exe().expect("test exe"))
        .args([
            "--ignored",
            "--nocapture",
            "--exact",
            "jobs::conn_e2e_tests::leak::leak_child",
        ])
        .env(LEAK_CHILD, "1")
        .envs(fake_cli::cleared_envs().map(|n| (n, KEY)))
        .output()
        .expect("run test exe");
    let (stdout, stderr) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "{stdout}"
    );
    let logs: Vec<_> = stdout.lines().filter(|l| l.starts_with("log:")).collect();
    let cli_skipped = stdout.lines().any(|l| l.starts_with(CLI_SKIPPED));
    let ran: &[&str] = if cli_skipped {
        eprintln!("t12_8: fake CLI unsupported on this OS, CLI conns skipped, HTTP 4 checked");
        &["openrouter"]
    } else {
        &["claude", "openrouter"]
    };
    for id in ran {
        let line = format!("run finished provider={id:?} class=ok");
        assert!(logs.iter().any(|l| l.contains(&line)), "{id} {logs:?}");
    }
    assert!(logs.iter().any(|l| l.contains("E_KEY")), "{logs:?}");
    for text in [&stdout, &stderr] {
        assert!(
            !text.contains(KEY) && !text.contains(MARK),
            "key in child output"
        );
    }
}

/// 요청마다 키는 방언의 인증 머리 줄 하나에만 있다(요청 줄·주소·본문에 없음).
fn assert_key_only_in_header(fake: &Fake) {
    for request in fake.requests.borrow().iter() {
        let lines: Vec<_> = request.lines().filter(|l| l.contains(MARK)).collect();
        assert_eq!(lines.len(), 1, "{}", fake.id);
        let line = lines[0].to_lowercase();
        let header = KEY_HEADERS.iter().find(|h| line.starts_with(*h));
        assert!(header.is_some(), "{} key outside auth header", fake.id);
    }
}

/// 가짜 CLI 가 받은 argv·env·stdin 에 표식이 없다(지우는 env 는 하나도 남지 않음, 실패 메시지는 이름만).
fn assert_cli_clean(fake: &Fake) {
    let Some(dir) = &fake.cli else {
        return;
    };
    for file in ["argv.log", "env.log", "stdin.log"] {
        let got = std::fs::read_to_string(dir.join(file)).expect(file);
        assert!(!got.contains(MARK), "{} {file}", fake.id);
    }
    let env = std::fs::read_to_string(dir.join("env.log")).unwrap();
    let left: Vec<_> = fake_cli::cleared_envs()
        .filter(|n| env.contains(&format!("{n}=")))
        .collect();
    assert!(env.is_empty(), "{} env not cleared: {left:?}", fake.id);
}

struct StdoutLog;

impl log::Log for StdoutLog {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, r: &log::Record) {
        println!("\nlog:{} {}: {}", r.level(), r.target(), r.args());
    }

    fn flush(&self) {}
}

#[test]
#[ignore = "t12_8_key_absent_from_logs_events_requests_and_cli 가 자식 프로세스로 실행한다"]
fn leak_child() {
    if std::env::var(LEAK_CHILD).is_err() {
        return;
    }
    log::set_logger(&StdoutLog).expect("only logger in the child");
    log::set_max_level(log::LevelFilter::Trace);
    let (mut seen, mut skipped) = (Vec::new(), Vec::new());
    for conn in &CONNS {
        let Some(gen) = Fake::new(conn.id, "leak-gen", designs, OK_CLI, ok_http) else {
            skipped.push(conn.id);
            continue;
        };
        let (events, _) = generate(conn.id, all(), &gen);
        assert_eq!(kinds(&events), ["started", "done"], "{}", conn.id);
        let fix = Fake::new(conn.id, "leak-edit", ops, OK_CLI, ok_http).unwrap();
        let (edited, _) = edit(all(), &fix);
        assert_eq!(kinds(&edited), ["started", "edited"], "{}", conn.id);
        for fake in [&gen, &fix] {
            assert_key_only_in_header(fake);
            assert_cli_clean(fake);
        }
        seen.extend(events.into_iter().chain(edited));
    }
    if !skipped.is_empty() {
        assert_eq!(skipped, SUBS, "only CLI conns may be skipped");
        println!("{CLI_SKIPPED}{skipped:?}");
    }
    let echo: [(&str, Steps); 4] = [
        ("anthropic", |_, _| {
            let error = json!({ "type": "authentication_error", "message": format!("invalid x-api-key {KEY}") });
            vec![Step::status(401).body(json!({ "type": "error", "error": error }).to_string())]
        }),
        ("openai", |_, _| {
            let error = json!({ "message": format!("Incorrect API key provided: {KEY}"), "code": "invalid_api_key" });
            vec![Step::status(400).body(json!({ "error": error }).to_string())]
        }),
        ("google", |_, _| {
            let error = json!({ "code": 400, "message": format!("API key not valid: {KEY}"), "status": "INVALID_ARGUMENT" });
            vec![Step::status(400).body(json!({ "error": error }).to_string())]
        }),
        ("openrouter", |_, _| {
            let error = json!({ "code": 400, "message": format!("Invalid key {KEY}") });
            vec![Step::status(400).body(json!({ "error": error }).to_string())]
        }),
    ];
    let mut failed = Vec::new();
    for (id, steps) in echo {
        let fake = Fake::new(id, "leak-echo", designs, OK_CLI, steps).unwrap();
        let (events, _) = generate(id, all(), &fake);
        assert_eq!(kinds(&events), ["started", "failed"], "{id}");
        assert_key_only_in_header(&fake);
        failed.push(events[1]["error"].clone());
    }
    assert_eq!(failed[0], named(ErrorCode::Key, "anthropic"));
    let masked = redact::mask(KEY);
    assert!(masked.ends_with("4f2a"), "{masked}");
    let said = [
        "Incorrect API key provided:",
        "API key not valid:",
        "Invalid key",
    ];
    for (got, said) in failed[1..].iter().zip(said) {
        assert_eq!(got["code"], "E_CLI", "{got}");
        assert_eq!(got["params"]["detail"], format!("{said} {masked}"), "{got}");
    }
    seen.extend(failed);
    let wire = serde_json::to_string(&seen).unwrap();
    assert!(!wire.contains(KEY) && !wire.contains(MARK), "key in events");
}
