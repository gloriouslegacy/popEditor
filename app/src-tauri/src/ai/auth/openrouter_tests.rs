// ai auth openrouter 테스트: 가짜 브라우저가 인가 주소의 callback_url·state 로 루프백에 직접 GET 하고, 교환은 가짜 함수로 바꾼다.
use super::*;
use crate::ai::keys::tests::store_lock;
use crate::platform;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::thread;

const CODE: &str = "or-auth-code-5e1f";
const KEY: &str = "popeditor-openrouter-test-KEY-3b9d";
const LONG: Duration = Duration::from_secs(30);
const LOG_CHILD: &str = "POPEDITOR_OPENROUTER_LOG_CHILD";
/// 아무도 세우지 않는 취소 플래그.
static IDLE: AtomicBool = AtomicBool::new(false);

type Exchanged = Result<String, ExchangeFail>;

struct Run {
    result: Result<Event, AppError>,
    url: Option<String>,
    replies: Vec<String>,
}

/// 로그인 한 번. `callbacks(state)` 가 돌려준 요청 대상을 차례로 루프백에 보낸다(응답 첫 줄을 모음).
fn run(
    callbacks: impl FnOnce(&str) -> Vec<String>,
    exchange: impl FnOnce(&str, &str, &AtomicBool) -> Exchanged,
    cancel: &AtomicBool,
    wait: Duration,
) -> Run {
    let mut seen = None;
    let browser = |url: &str| {
        let (port, targets) = (port_of(url), callbacks(&param(url, "state")));
        let sender = thread::spawn(move || targets.iter().map(|t| get(port, t)).collect());
        seen = Some((url.to_owned(), sender));
        Ok(())
    };
    let result = login_with(cancel, browser, exchange, wait);
    let (url, replies) = match seen {
        Some((url, sender)) => (Some(url), sender.join().expect("sender")),
        None => (None, Vec::new()),
    };
    Run {
        result,
        url,
        replies,
    }
}

fn ok_callback(state: &str) -> Vec<String> {
    vec![format!("/callback?code={CODE}&state={state}")]
}

fn exchange_ok(code: &str, _: &str, _: &AtomicBool) -> Exchanged {
    assert_eq!(code, CODE);
    Ok(KEY.to_owned())
}

fn param(url: &str, name: &str) -> String {
    let query = url.split_once('?').expect("query").1;
    let mut values = query
        .split('&')
        .filter_map(|p| p.strip_prefix(&format!("{name}=")));
    values.next().expect("param").to_owned()
}

fn port_of(url: &str) -> u16 {
    let callback = param(url, "callback_url");
    let rest = callback
        .strip_prefix("http%3A%2F%2Flocalhost%3A")
        .expect("localhost callback");
    let port = rest.strip_suffix("%2Fcallback").expect("callback path");
    port.parse().expect("port")
}

fn get(port: u16, target: &str) -> String {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect");
    write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").expect("write");
    let mut reply = String::new();
    stream.read_to_string(&mut reply).expect("read");
    reply.lines().next().unwrap_or_default().to_owned()
}

fn login_err() -> AppError {
    AppError::new(ErrorCode::Login, &[("provider", "L_CONN_OPENROUTER")])
}

fn card_err(card: &str) -> AppError {
    AppError::new(
        ErrorCode::Login,
        &[("provider", "L_CONN_OPENROUTER"), ("card", card)],
    )
}

fn stored() -> Option<String> {
    keys::load(ID).expect("readable")
}

#[test]
fn success_saves_and_registers_key_from_s256_exchange() {
    let _guard = store_lock();
    let mut sent = None;
    let exchange = |code: &str, verifier: &str, _: &AtomicBool| {
        sent = Some((code.to_owned(), verifier.to_owned()));
        Ok(KEY.to_owned())
    };
    let run = run(ok_callback, exchange, &IDLE, LONG);
    assert_eq!(run.result, Ok(Event::Finished));
    assert_eq!(run.replies, ["HTTP/1.1 200 OK"]);
    assert_eq!(stored().as_deref(), Some(KEY));
    keys::delete(ID).expect("cleanup");
    assert_eq!(redact::redact_registered(KEY), redact::mask(KEY));
    let (code, verifier) = sent.expect("exchanged");
    assert_eq!(code, CODE);
    let url = run.url.expect("browser opened");
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    assert_eq!(param(&url, "code_challenge"), challenge);
    assert_eq!(param(&url, "code_challenge_method"), "S256");
}

#[test]
fn authorize_url_has_exact_params_without_expiration_or_limit() {
    let state = pkce::state().expect("state");
    let url = authorize_url("http://localhost:4242/callback", "ch_-A1", &state);
    let (base, query) = url.split_once('?').expect("query");
    assert_eq!(base, "https://openrouter.ai/auth");
    let names: Vec<_> = query.split('&').map(|p| p.split('=').next()).collect();
    let want = [
        "callback_url",
        "code_challenge",
        "code_challenge_method",
        "state",
    ];
    assert_eq!(names, want.map(Some));
    assert_eq!(
        param(&url, "callback_url"),
        "http%3A%2F%2Flocalhost%3A4242%2Fcallback"
    );
    assert_eq!(param(&url, "code_challenge"), "ch_-A1");
    assert_eq!(param(&url, "code_challenge_method"), "S256");
    assert_eq!(param(&url, "state"), state.as_str());
    assert!(
        !url.contains("expiration") && !url.contains("limit"),
        "{url}"
    );
}

#[test]
fn denial_without_state_is_ignored_then_real_callback_succeeds() {
    let _guard = store_lock();
    let callbacks = |state: &str| {
        let mut all = vec!["/callback?error=access_denied".to_owned()];
        all.extend(ok_callback(state));
        all
    };
    let run = run(callbacks, exchange_ok, &IDLE, LONG);
    assert_eq!(run.result, Ok(Event::Finished));
    assert_eq!(run.replies, ["HTTP/1.1 404 Not Found", "HTTP/1.1 200 OK"]);
    assert_eq!(stored().as_deref(), Some(KEY));
    keys::delete(ID).expect("cleanup");
}

#[test]
fn exchange_failures_translate_and_save_nothing() {
    let _guard = store_lock();
    let busy = AppError::new(ErrorCode::AiBusy, &[("provider", "L_CONN_OPENROUTER")]);
    let verify = card_err(VERIFY_FAILED);
    let cases = [
        (ExchangeFail::Refused, verify.clone()),
        (ExchangeFail::BadResponse, verify.clone()),
        (ExchangeFail::Status(401), verify),
        (ExchangeFail::Busy, busy),
        (
            ExchangeFail::Network {
                cause: "connect refused".to_owned(),
            },
            AppError::new(ErrorCode::Network, &[]),
        ),
    ];
    for (fail, want) in cases {
        let name = format!("{fail:?}");
        let run = run(ok_callback, |_, _, _| Err(fail), &IDLE, LONG);
        assert_eq!(run.result, Err(want), "{name}");
        assert_eq!(stored(), None, "{name}");
    }
}

/// spec F12 예외: 루프백 포트를 못 열면 `로그인 창을 열지 못했습니다`, 콜백 거절·code 없음·수신 오류는 `로그인을 확인하지 못했습니다`.
#[test]
fn callback_failures_carry_the_settings_card() {
    assert_eq!(callback_error(Fail::Bind), card_err(OPEN_FAILED));
    for fail in [Fail::Refused, Fail::NoCode, Fail::Io] {
        assert_eq!(callback_error(fail), card_err(VERIFY_FAILED), "{fail:?}");
    }
}

/// T14.5: auth 오류 params 는 키·id·숫자만 — 값에 한글 0, provider 는 conn 표의 `L_CONN_` 키.
#[test]
fn auth_error_params_are_keys_without_hangul() {
    use super::super::cli_logout::logout_in;
    use super::super::cli_plan::{check_code, conn_error, Plan};
    let missing = std::env::temp_dir().join("popeditor-no-such-cli");
    let plan = Plan::find("codex", |_| Some(missing.clone())).expect("plan");
    let errors = [
        check_code("").expect_err("empty code"),
        conn_error(),
        Plan::find("claude", |_| None).err().expect("not installed"),
        logout_in(&plan, &std::env::temp_dir(), None).expect_err("not installed"),
        callback_error(Fail::Bind),
        exchange_error(&ExchangeFail::Busy),
        exchange_error(&ExchangeFail::Status(401)),
    ];
    let hangul = |c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}');
    for e in &errors {
        let params = serde_json::to_value(e).expect("serializes")["params"].clone();
        assert!(!params.to_string().chars().any(hangul), "{params}");
        if let Some(p) = params.get("provider") {
            let key = p.as_str().unwrap_or_default();
            assert!(key.starts_with("L_CONN_"), "{params}");
        }
    }
}

#[test]
fn bad_key_format_from_exchange_saves_nothing() {
    let _guard = store_lock();
    for key in ["popeditor-or-test bad-7c7c", "popeditor-or-test-가"] {
        let exchange = |_: &str, _: &str, _: &AtomicBool| Ok(key.to_owned());
        let run = run(ok_callback, exchange, &IDLE, LONG);
        assert_eq!(run.result, Err(login_err()), "{key:?}");
        assert_eq!(stored(), None, "{key:?}");
    }
}

#[test]
fn cancel_expiry_and_denial_end_quietly_without_saving() {
    let _guard = store_lock();
    let cancel = AtomicBool::new(false);
    let flag = |_: &str| {
        cancel.store(true, Ordering::SeqCst);
        Vec::new()
    };
    let cancelled = run(flag, exchange_ok, &cancel, LONG);
    assert_eq!(cancelled.result, Ok(Event::Cancelled));
    let short = Duration::from_millis(300);
    let expired = run(|_| Vec::new(), exchange_ok, &IDLE, short);
    assert_eq!(expired.result, Ok(Event::Expired));
    let denied = |state: &str| vec![format!("/callback?error=access_denied&state={state}")];
    let denied = run(denied, exchange_ok, &IDLE, LONG);
    assert_eq!(denied.result, Ok(Event::Cancelled));
    let mid = |_: &str, _: &str, _: &AtomicBool| Err(ExchangeFail::Cancelled);
    let mid = run(ok_callback, mid, &IDLE, LONG);
    assert_eq!(mid.result, Ok(Event::Cancelled));
    assert_eq!(stored(), None);
}

/// 잠김은 테스트 흉내(저장한 항목이 있어야 보임)로: 다른 연결의 키만 잠겨도, OpenRouter 키가 잠겨도 브라우저를 열지 않는다.
#[test]
fn locked_keystore_is_keystore_error_before_browser() {
    let _guard = store_lock();
    let key = "popeditor-or-test-LOCK-1f1f";
    for id in ["anthropic", ID] {
        let saved = match id {
            ID => keys::save_login(id, key),
            _ => keys::save(id, key).map(drop),
        };
        saved.expect("saved");
        platform::cred_test_lock(true);
        let opened = Mutex::new(false);
        let browser = |_: &str| {
            *opened.lock().expect("flag") = true;
            Ok(())
        };
        let result = login_with(&IDLE, browser, exchange_ok, LONG);
        assert_eq!(result, Err(AppError::new(ErrorCode::Keystore, &[])), "{id}");
        assert!(!*opened.lock().expect("flag"), "{id}");
        let still_locked = keys::status(id);
        assert_eq!(still_locked, Ok(keys::KeyState::Locked), "no window {id}");
        assert!(platform::cred_unlock().expect("unlock"));
        keys::delete(id).expect("cleanup");
    }
}

/// 브라우저가 열린 뒤 잠기면 code 를 교환하지 않는다(OpenRouter 쪽에 저장 못 한 키가 생기지 않음).
#[test]
fn keystore_locked_after_callback_skips_exchange() {
    let _guard = store_lock();
    keys::save("anthropic", "popeditor-or-test-LOCK-2e2e").expect("saved");
    let lock_then_call = |state: &str| {
        platform::cred_test_lock(true);
        ok_callback(state)
    };
    let mut calls = 0;
    let exchange = |_: &str, _: &str, _: &AtomicBool| {
        calls += 1;
        Ok(KEY.to_owned())
    };
    let run = run(lock_then_call, exchange, &IDLE, LONG);
    assert_eq!(run.result, Err(AppError::new(ErrorCode::Keystore, &[])));
    assert_eq!(calls, 0);
    assert!(platform::cred_unlock().expect("unlock"));
    assert_eq!(stored(), None);
    keys::delete("anthropic").expect("cleanup");
}

#[test]
fn cancel_before_start_opens_no_browser() {
    let _guard = store_lock();
    let cancel = AtomicBool::new(true);
    let mut opened = 0;
    let browser = |_: &str| {
        opened += 1;
        Ok(())
    };
    let result = login_with(&cancel, browser, exchange_ok, LONG);
    assert_eq!(result, Ok(Event::Cancelled));
    assert_eq!(opened, 0);
}

/// 로그는 자식 프로세스에서 모은다(이 테스트 바이너리의 로거는 다른 테스트가 이미 쓴다).
#[test]
fn logs_and_errors_have_no_code_verifier_state_or_key() {
    let out = std::process::Command::new(std::env::current_exe().expect("test exe"))
        .args([
            "--ignored",
            "--nocapture",
            "--exact",
            "ai::auth::openrouter::tests::log_child",
        ])
        .env(LOG_CHILD, "1")
        .output()
        .expect("run test exe");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
}

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, r: &log::Record) {
        let line = format!("{} {}: {}", r.level(), r.target(), r.args());
        LINES.lock().expect("lines").push(line);
    }
    fn flush(&self) {}
}

#[test]
#[ignore = "logs_and_errors_have_no_code_verifier_state_or_key 가 자식 프로세스로 실행한다"]
fn log_child() {
    if std::env::var(LOG_CHILD).is_err() {
        return;
    }
    log::set_logger(&Capture).expect("only logger in the child");
    log::set_max_level(log::LevelFilter::Debug);
    let mut secrets = vec![CODE.to_owned(), KEY.to_owned()];
    let mut exchanges = [Ok(KEY.to_owned()), Err(ExchangeFail::Refused)].into_iter();
    let mut record = |_: &str, verifier: &str, _: &AtomicBool| {
        secrets.push(verifier.to_owned());
        exchanges.next().expect("two logins")
    };
    let ok = run(ok_callback, &mut record, &IDLE, LONG);
    assert_eq!(ok.result, Ok(Event::Finished));
    keys::delete(ID).expect("cleanup");
    let refused = run(ok_callback, &mut record, &IDLE, LONG);
    let err = refused.result.expect_err("refused");
    for url in [ok.url, refused.url].into_iter().flatten() {
        secrets.push(param(&url, "state"));
    }
    let lines = LINES.lock().expect("lines").join("\n");
    let ended = "openrouter login ended result=Finished";
    assert!(lines.contains(ended), "{lines}");
    let wire = serde_json::to_string(&err).expect("serializes");
    let shown = format!("{lines}{err:?}{wire}{}", err.cause().unwrap_or(""));
    for secret in &secrets {
        assert!(!shown.contains(secret.as_str()), "{secret} {shown}");
    }
}
