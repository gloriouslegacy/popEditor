// ai run 테스트(run.rs 의 `mod tests`): 가짜 CLI 로 spec F6 원인 표의 CLI 쪽 원인과 정상 payload 를 재현한다.
use super::super::fake_cli::{fail, ok, record, slow, tree, write};
use super::super::{discover, AuthKind};
use super::*;
use std::path::Path;
use std::sync::atomic::Ordering;

const KEY: &str = "sk-test-RUNKEY-SENTINEL-00000000c0de";
const PROMPT: &str = "PROMPT-MARKER-run-4b2d";
const SCHEMA: &str = r#"{"type":"object"}"#;
const DESIGNS: &str = r#"{"designs":[]}"#;

fn input(provider: &str, auth: AuthKind) -> RunInput {
    RunInput {
        provider: provider.to_owned(),
        stdin: PROMPT.to_owned(),
        schema: SCHEMA.to_owned(),
        attachments: Vec::new(),
        auth,
        // 모델·강도 인자 없음(codex 기본값).
        choice: model::normalize("codex", None, None),
        deadline: DEADLINE,
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

/// 가짜 CLI 폴더만 보는 탐색 + 저장된 키(`stored`)를 주는 키 읽기.
fn go(dir: &Path, input: &RunInput, stored: Option<&str>) -> Result<String, RunError> {
    let dirs = [dir.to_path_buf()];
    let locate = |cmd: &str| discover::find(cmd, None, &dirs);
    let load = |_: &str| Ok(stored.map(str::to_owned));
    run_with(input, &locate, &load)
}

fn err(code: ErrorCode, params: &[(&str, &str)]) -> Result<String, AppError> {
    Err(AppError::new(code, params))
}

fn named(code: ErrorCode, provider: &str) -> Result<String, AppError> {
    err(code, &[("provider", provider)])
}

fn app(r: Result<String, RunError>) -> Result<String, AppError> {
    r.map_err(|e| e.app_error())
}

/// 실측 문구 고정본(design/ai-cli.md). claude 미로그인은 종료 1 + `is_error` 봉투.
const CLAUDE_LOGIN: &str = r#"{"is_error":true,"result":"Not logged in · Please run /login"}"#;
const CODEX_LIMIT: &str = "■ You\u{2019}ve hit your usage limit. Try again later.";
const CLAUDE_BAD_KEY: &str = "Invalid API key · Fix external API key";
const AGY: &str = "Gemini/Antigravity";

#[test]
fn each_cli_cause_maps_to_code_and_params() {
    use AuthKind::{Account, ApiKey};
    use ErrorCode as E;
    let agy_detail = &[("provider", AGY), ("detail", "Error: boom")];
    let unknown = &[("provider", "Claude"), ("detail", "알 수 없는 오류")];
    let login = format!("{}\nexit 1", ok(CLAUDE_LOGIN));
    let rows = [
        ("login", "claude", Account, login),
        ("limit", "codex", Account, fail(1, CODEX_LIMIT)),
        ("key", "claude", ApiKey, fail(1, CLAUDE_BAD_KEY)),
        ("cli", "agy", Account, fail(2, "Error: boom\nmore")),
        ("cli-empty", "claude", Account, fail(3, "")),
        ("bad", "claude", Account, ok("not json")),
    ];
    let want = [
        named(E::Login, "Claude"),
        named(E::Limit, "ChatGPT/Codex"),
        named(E::Key, "Claude"),
        err(E::Cli, agy_detail),
        err(E::Cli, unknown),
        named(E::BadResponse, "Claude"),
    ];
    for ((tag, id, auth, action), want) in rows.into_iter().zip(want) {
        let Some(dir) = write(tag, id, &action) else {
            return;
        };
        let got = app(go(&dir, &input(id, auth), Some(KEY)));
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(got, want, "{tag}");
    }
}

#[test]
fn missing_cli_unknown_provider_and_api_key_without_stored_key() {
    let Some(dir) = write("missing", "codex", &ok("{}")) else {
        return;
    };
    let missing = app(go(&dir, &input("claude", AuthKind::Account), None));
    let unknown = app(run(&input("nope", AuthKind::Account)));
    let no_key = app(go(&dir, &input("codex", AuthKind::ApiKey), None));
    let ran = record(&dir, "argv.log");
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(missing, named(ErrorCode::CliMissing, "Claude"));
    assert_eq!(unknown, err(ErrorCode::NoProvider, &[]));
    assert_eq!(no_key, named(ErrorCode::KeyRead, "ChatGPT/Codex"));
    assert_eq!(ran, "", "CLI must not run without a stored key");
}

/// spec F6 표 E_KEY_READ 행: 실행 직전 키링이 잠겨 있으면 CLI 를 띄우지 않는다(실제 `keys::load` + 잠김 흉내).
#[test]
fn t6_1_locked_key_is_key_read_and_cli_does_not_run() {
    let Some(dir) = write("locked", "claude", &ok("{}")) else {
        return;
    };
    let _store = keys::tests::store_lock();
    keys::save("claude", KEY).expect("saved");
    crate::platform::cred_test_lock(true);
    let dirs = [dir.to_path_buf()];
    let locate = |cmd: &str| discover::find(cmd, None, &dirs);
    let got = run_with(&input("claude", AuthKind::ApiKey), &locate, &keys::load);
    let ran = record(&dir, "argv.log");
    keys::unlock().expect("unlock");
    keys::delete("claude").expect("cleanup");
    std::fs::remove_dir_all(&dir).expect("cleanup");
    let err = got.expect_err("locked");
    let text =
        "E_KEY_READ: Claude API 키를 읽을 수 없습니다. 설정에서 잠금을 풀거나 키를 확인하세요";
    assert_eq!(err.app_error().to_string(), text);
    assert!(!format!("{err:?}").contains(KEY));
    assert_eq!(ran, "", "CLI must not run with a locked key");
}

#[test]
fn deadline_exceeded_is_timeout() {
    let Some(dir) = write("timeout", "claude", &slow(5)) else {
        return;
    };
    let mut req = input("claude", AuthKind::Account);
    req.deadline = Duration::from_millis(300);
    let start = Instant::now();
    let got = app(go(&dir, &req, None));
    let elapsed = start.elapsed();
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(got, err(ErrorCode::Timeout, &[("provider", "Claude")]));
    assert!(elapsed < Duration::from_secs(3), "{elapsed:?}");
}

#[test]
fn cancel_flag_kills_tree_and_is_cancelled() {
    let pid_dir = std::env::temp_dir().join(format!("popeditor-run-{}-pid", std::process::id()));
    std::fs::create_dir_all(&pid_dir).expect("create dir");
    let pid_file = pid_dir.join("grandchild.pid");
    let Some(dir) = write("cancel", "claude", &tree(&pid_file)) else {
        return;
    };
    let req = input("claude", AuthKind::Account);
    let cancel = Arc::clone(&req.cancel);
    let setter = std::thread::spawn(move || {
        let start = Instant::now();
        while !pid_file.is_file() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        cancel.store(true, Ordering::Relaxed);
        Instant::now()
    });
    let got = app(go(&dir, &req, None));
    let after_cancel = setter.join().expect("setter").elapsed();
    std::fs::remove_dir_all(&dir).expect("cleanup");
    std::fs::remove_dir_all(&pid_dir).expect("cleanup");
    assert_eq!(got, err(ErrorCode::Cancelled, &[]));
    assert!(after_cancel < Duration::from_secs(1), "{after_cancel:?}");
}

#[test]
fn account_payload_has_prompt_on_stdin_only_and_no_key_env() {
    let envelope = format!(r#"{{"structured_output":{DESIGNS}}}"#);
    let Some(dir) = write("ok-account", "claude", &ok(&envelope)) else {
        return;
    };
    let got = go(&dir, &input("claude", AuthKind::Account), Some(KEY));
    let [argv, env, stdin] = ["argv.log", "env.log", "stdin.log"].map(|f| record(&dir, f));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(got, Ok(DESIGNS.to_owned()));
    let want = ["-p", "--output-format", "json", "--json-schema", SCHEMA];
    assert_eq!(argv.lines().collect::<Vec<_>>(), want);
    assert_eq!(env, "", "account auth runs without key env");
    assert_eq!(stdin, PROMPT);
}

#[test]
fn api_key_payload_sets_key_env_only_and_copies_attachments() {
    let src = std::env::temp_dir().join(format!("popeditor-run-{}-src", std::process::id()));
    std::fs::create_dir_all(&src).expect("create dir");
    std::fs::write(src.join("photo.PNG"), b"png").expect("write");
    let text = serde_json::to_string(DESIGNS).expect("json");
    let line =
        format!(r#"{{"type":"item.completed","item":{{"type":"agent_message","text":{text}}}}}"#);
    let Some(dir) = write("ok-key", "codex", &ok(&line)) else {
        return;
    };
    let mut req = input("codex", AuthKind::ApiKey);
    req.attachments = vec![Attachment {
        source: src.join("photo.PNG"),
        ext: ImageExt::parse("PNG").expect("png"),
    }];
    let got = go(&dir, &req, Some(KEY));
    let [argv, env, cwd] = ["argv.log", "env.log", "cwd.log"].map(|f| record(&dir, f));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    std::fs::remove_dir_all(&src).expect("cleanup");
    assert_eq!(got, Ok(DESIGNS.to_owned()));
    assert_eq!(env, "OPENAI_API_KEY\n");
    assert_eq!(cwd, format!("a1.png\n{SCHEMA_FILE}\n"));
    assert!(!argv.contains(KEY) && !argv.contains(PROMPT), "{argv}");
    assert!(argv.lines().any(|a| a.ends_with("a1.png")), "{argv}");
}

/// T2.9: 모델·강도 인자는 run_args 앞, claude `--add-dir` 는 맨 끝. CLI 기본값이면 모델 인자 없음,
/// 강도를 지원하지 않는 CLI(codex)면 강도 인자 없음.
#[test]
fn model_and_effort_args_go_before_run_args() {
    let src = std::env::temp_dir().join(format!("popeditor-run-{}-msrc", std::process::id()));
    std::fs::create_dir_all(&src).expect("create dir");
    std::fs::write(src.join("p.png"), b"png").expect("write");
    let (Some(dir), Some(codex_dir)) = (
        write("model", "claude", &ok("{}")),
        write("model-codex", "codex", &ok("{}")),
    ) else {
        return;
    };
    let argv = |dir: &Path, id: &str, choice: ModelChoice, attach: bool| {
        let mut req = input(id, AuthKind::Account);
        req.choice = choice;
        if attach {
            let source = src.join("p.png");
            let ext = ImageExt::Png;
            req.attachments = vec![Attachment { source, ext }];
        }
        let _ = go(dir, &req, None);
        let log = record(dir, "argv.log");
        log.lines().map(str::to_owned).collect::<Vec<_>>()
    };
    let sonnet = model::validate("claude", Some("claude-sonnet-5-5"), Some("high")).unwrap();
    let full = argv(&dir, "claude", sonnet, true);
    let low = model::validate("claude", None, Some("low")).unwrap();
    let default_low = argv(&dir, "claude", low, false);
    let codex_choice = model::normalize("codex", Some("claude-sonnet-5-5"), Some("high"));
    let codex = argv(&codex_dir, "codex", codex_choice, false);
    for d in [&dir, &codex_dir, &src] {
        std::fs::remove_dir_all(d).expect("cleanup");
    }
    let head = ["--model", "claude-sonnet-5-5", "--effort", "high", "-p"];
    assert_eq!(full[..5], head, "{full:?}");
    assert_eq!(full[full.len() - 2], "--add-dir", "{full:?}");
    let want = [
        "--effort",
        "low",
        "-p",
        "--output-format",
        "json",
        "--json-schema",
        SCHEMA,
    ];
    assert_eq!(default_low, want);
    assert!(
        !codex.iter().any(|a| a == "--model" || a == "--effort"),
        "{codex:?}"
    );
    assert_eq!(codex.first().map(String::as_str), Some("exec"), "{codex:?}");
}

#[test]
fn level_is_info_only_for_cancelled() {
    use log::Level::{Error, Info};
    use RunErrorKind as K;
    let rows = [
        (Cause::NoProvider, Error),
        (Cause::Missing, Error),
        (Cause::Timeout, Error),
        (Cause::Cancelled, Info),
        (Cause::KeyRead, Error),
        (Cause::Cli(K::Limit), Error),
        (Cause::Cli(K::Login), Error),
        (Cause::Cli(K::Key), Error),
        (Cause::Cli(K::Cli { detail: None }), Error),
        (Cause::Cli(K::BadEnvelope), Error),
    ];
    for (cause, want) in rows {
        let e = RunError {
            provider: "",
            cause: cause.clone(),
            why: None,
        };
        assert_eq!(e.level(), want, "{cause:?}");
    }
}

const STDOUT: &str = "STDOUT-MARKER-run-7c1e";

/// why 는 봉투 사유·io 단계·키 저장소 원인을 싣고, 키·프롬프트·CLI 출력 원문은 싣지 않는다.
#[test]
fn why_carries_cause_without_raw_text() {
    let Some(dir) = write("why", "claude", &ok(STDOUT)) else {
        return;
    };
    let dirs = [dir.to_path_buf()];
    let locate = |cmd: &str| discover::find(cmd, None, &dirs);
    let broken = |_: &str| Err(AppError::new(ErrorCode::Keystore, &[]).with_cause("os_code=1312"));
    let keystore = run_with(&input("claude", AuthKind::ApiKey), &locate, &broken);
    let bad = go(&dir, &input("claude", AuthKind::Account), Some(KEY));
    let no_key = go(&dir, &input("claude", AuthKind::ApiKey), None);
    let mut req = input("claude", AuthKind::Account);
    req.attachments = vec![Attachment {
        source: dir.join("absent.png"),
        ext: ImageExt::Png,
    }];
    let io = go(&dir, &req, None);
    std::fs::remove_dir_all(&dir).expect("cleanup");
    let rows = [
        (keystore, ErrorCode::KeyRead, "os_code=1312"),
        (bad, ErrorCode::BadResponse, "envelope"),
        (no_key, ErrorCode::KeyRead, "no stored key"),
        (io, ErrorCode::Cli, "work dir prepare"),
    ];
    for (got, code, part) in rows {
        let e = got.expect_err("must fail");
        let why = e.why.clone().unwrap_or_default();
        assert_eq!(e.cause.code(), code, "{why}");
        assert_eq!(e.level(), log::Level::Error, "{why}");
        assert!(why.contains(part), "{why}");
        assert!(!why.contains(KEY) && !why.contains(PROMPT) && !why.contains(STDOUT));
    }
}

#[test]
fn image_ext_allow_list_normalizes_and_rejects_others() {
    let good = ["png", "JPEG", "Jpg", "svg"].map(ImageExt::parse);
    let bad = ["gif", "-png", "", "png "].map(ImageExt::parse);
    use ImageExt::{Jpg, Png, Svg};
    assert_eq!(good, [Some(Png), Some(Jpg), Some(Jpg), Some(Svg)]);
    assert_eq!(bad, [None; 4]);
}
