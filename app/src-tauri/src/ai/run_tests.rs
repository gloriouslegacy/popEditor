// ai run 테스트(run.rs 의 `mod tests`): 가짜 CLI 로 spec F6 원인 표의 CLI 쪽 원인과 정상 payload 를 재현한다.
use super::super::discover;
use super::super::fake_cli::{fail, ok, record, slow, tree, write};
use super::*;
use crate::error::ErrorCode;
use std::path::Path;
use std::sync::atomic::Ordering;

const PROMPT: &str = "PROMPT-MARKER-run-4b2d";
const SCHEMA: &str = r#"{"type":"object"}"#;
const DESIGNS: &str = r#"{"designs":[]}"#;
const CLAUDE_ARGS: [&str; 11] = [
    "-p",
    "--output-format",
    "json",
    "--json-schema",
    SCHEMA,
    "--no-session-persistence",
    "--safe-mode",
    "--tools",
    "Read",
    "--permission-mode",
    "dontAsk",
];

fn input(provider: &str) -> RunInput {
    RunInput {
        provider: provider.to_owned(),
        stdin: PROMPT.to_owned(),
        schema: SCHEMA.to_owned(),
        attachments: Vec::new(),
        choice: ModelChoice {
            model: None,
            effort: None,
        },
        deadline: DEADLINE,
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

/// 가짜 CLI 폴더만 보는 탐색.
fn go(dir: &Path, input: &RunInput) -> Result<String, RunError> {
    let dirs = [dir.to_path_buf()];
    run_with(
        input,
        &|cmd: &str| discover::find(cmd, None, &dirs),
        &PROD_HTTP,
    )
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
const CLAUDE: &str = "L_CONN_CLAUDE";

#[test]
fn each_cli_cause_maps_to_code_and_params() {
    use ErrorCode as E;
    let agy_detail = &[("provider", "L_CONN_AGY"), ("detail", "Error: boom")];
    let unknown = &[("provider", CLAUDE), ("detail", "L_AI_UNKNOWN_DETAIL")];
    let login = format!("{}\nexit 1", ok(CLAUDE_LOGIN));
    let rows = [
        ("login", "claude", login),
        ("limit", "codex", fail(1, CODEX_LIMIT)),
        ("cli", "agy", fail(2, "Error: boom\nmore")),
        ("cli-empty", "claude", fail(3, "")),
        ("bad", "claude", ok("not json")),
    ];
    let want = [
        named(E::Login, CLAUDE),
        named(E::Limit, "L_CONN_CODEX"),
        err(E::Cli, agy_detail),
        err(E::Cli, unknown),
        named(E::BadResponse, CLAUDE),
    ];
    for ((tag, id, action), want) in rows.into_iter().zip(want) {
        let Some(dir) = write(tag, id, &action) else {
            return;
        };
        let got = app(go(&dir, &input(id)));
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(got, want, "{tag}");
    }
}

#[test]
fn missing_cli_and_unknown_provider() {
    let Some(dir) = write("missing", "codex", &ok("{}")) else {
        return;
    };
    let missing = app(go(&dir, &input("claude")));
    let unknown = app(run(&input("nope")));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(missing, named(ErrorCode::CliMissing, CLAUDE));
    assert_eq!(unknown, err(ErrorCode::NoProvider, &[]));
}

#[test]
fn deadline_exceeded_is_timeout() {
    let Some(dir) = write("timeout", "claude", &slow(5)) else {
        return;
    };
    let mut req = input("claude");
    req.deadline = Duration::from_millis(300);
    let start = Instant::now();
    let got = app(go(&dir, &req));
    let elapsed = start.elapsed();
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(got, err(ErrorCode::Timeout, &[("provider", CLAUDE)]));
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
    let req = input("claude");
    let cancel = Arc::clone(&req.cancel);
    let setter = std::thread::spawn(move || {
        let start = Instant::now();
        while !pid_file.is_file() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        cancel.store(true, Ordering::Relaxed);
        Instant::now()
    });
    let got = app(go(&dir, &req));
    let after_cancel = setter.join().expect("setter").elapsed();
    std::fs::remove_dir_all(&dir).expect("cleanup");
    std::fs::remove_dir_all(&pid_dir).expect("cleanup");
    assert_eq!(got, err(ErrorCode::Cancelled, &[]));
    assert!(after_cancel < Duration::from_secs(1), "{after_cancel:?}");
}

/// 다른 테스트의 실행도 같은 수에 들어가므로 `cli_busy` 는 도는 동안 참인 것만 보고, 되돌림은 따로 만든 수로 본다.
#[test]
fn running_cli_is_counted_and_panic_gives_the_count_back() {
    let pid_file = std::env::temp_dir().join(format!("popeditor-busy-{}.pid", std::process::id()));
    let Some(dir) = write("busy", "claude", &tree(&pid_file)) else {
        return;
    };
    let req = input("claude");
    let cancel = Arc::clone(&req.cancel);
    let busy = std::thread::scope(|s| {
        let running = s.spawn(|| go(&dir, &req));
        while !pid_file.is_file() && !running.is_finished() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let busy = cli_busy();
        cancel.store(true, Ordering::Relaxed);
        busy
    });
    std::fs::remove_dir_all(&dir).expect("cleanup");
    std::fs::remove_file(&pid_file).expect("cleanup");
    assert!(busy);

    let count = AtomicUsize::new(0);
    let panicked = std::panic::catch_unwind(|| {
        let _running = Counted::new(&count);
        assert_eq!(count.load(Ordering::Relaxed), 1);
        panic!("injected run panic");
    });
    assert!(panicked.is_err());
    assert_eq!(count.load(Ordering::Relaxed), 0);
}

#[test]
fn payload_has_prompt_on_stdin_only_and_no_key_env() {
    let envelope = format!(r#"{{"structured_output":{DESIGNS}}}"#);
    let Some(dir) = write("ok-account", "claude", &ok(&envelope)) else {
        return;
    };
    let got = go(&dir, &input("claude"));
    let [argv, env, stdin] = ["argv.log", "env.log", "stdin.log"].map(|f| record(&dir, f));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(got, Ok(DESIGNS.to_owned()));
    assert_eq!(argv.lines().collect::<Vec<_>>(), CLAUDE_ARGS);
    let names: Vec<_> = env.lines().filter_map(|l| l.split('=').next()).collect();
    assert!(env.is_empty(), "runs without key env: {names:?}");
    assert_eq!(stdin, PROMPT);
}

/// agy 1.5.31+ 는 `-p` 가 값을 받는다: 프롬프트는 argv 가 아니라 stdin 의 stream-json 한 줄, 답은 마지막 result 줄.
#[test]
fn agy_prompt_is_one_stream_json_line_on_stdin() {
    let response = serde_json::to_string(DESIGNS).expect("json");
    let out = format!(
        "{{\"event\":\"step_update\",\"step_update\":{{}}}}\n\
         {{\"event\":\"result\",\"result\":{{\"status\":\"SUCCESS\",\"response\":{response}}}}}\n"
    );
    let Some(dir) = write("ok-agy", "agy", &ok(&out)) else {
        return;
    };
    let got = go(&dir, &input("agy"));
    let [argv, stdin] = ["argv.log", "stdin.log"].map(|f| record(&dir, f));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(got, Ok(DESIGNS.to_owned()));
    let want = [
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
    ];
    assert_eq!(argv.lines().collect::<Vec<_>>(), want);
    let line = serde_json::json!({ "event": "user", "message": { "content": PROMPT } });
    assert_eq!(stdin, format!("{line}\n"));
}

#[test]
fn payload_copies_attachments_into_work_dir() {
    let src = std::env::temp_dir().join(format!("popeditor-run-{}-src", std::process::id()));
    std::fs::create_dir_all(&src).expect("create dir");
    std::fs::write(src.join("photo.PNG"), b"png").expect("write");
    let text = serde_json::to_string(DESIGNS).expect("json");
    let line =
        format!(r#"{{"type":"item.completed","item":{{"type":"agent_message","text":{text}}}}}"#);
    let Some(dir) = write("ok-key", "codex", &ok(&line)) else {
        return;
    };
    let mut req = input("codex");
    req.attachments = vec![Attachment {
        source: src.join("photo.PNG"),
        ext: ImageExt::parse("PNG").expect("png"),
        name: "photo.PNG".to_owned(),
    }];
    let got = go(&dir, &req);
    let [argv, cwd] = ["argv.log", "cwd.log"].map(|f| record(&dir, f));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    std::fs::remove_dir_all(&src).expect("cleanup");
    assert_eq!(got, Ok(DESIGNS.to_owned()));
    assert_eq!(cwd, format!("a1.png\n{SCHEMA_FILE}\n"));
    assert!(!argv.contains(PROMPT), "{argv}");
    assert!(argv.lines().any(|a| a.ends_with("a1.png")), "{argv}");
}

/// T2.9: 모델·강도 인자는 run_args 앞, claude `--add-dir` 는 맨 끝, codex 는 `exec` 바로 뒤.
/// CLI 기본값이면 모델 인자 없음.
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
        let mut req = input(id);
        req.choice = choice;
        if attach {
            let source = src.join("p.png");
            let ext = ImageExt::Png;
            let name = "p.png".to_owned();
            req.attachments = vec![Attachment { source, ext, name }];
        }
        let _ = go(dir, &req);
        let log = record(dir, "argv.log");
        log.lines().map(str::to_owned).collect::<Vec<_>>()
    };
    let sonnet = model::validate("claude", Some("claude-sonnet-5-5"), Some("high")).unwrap();
    let full = argv(&dir, "claude", sonnet, true);
    let low = model::normalize("claude", None, Some("low"));
    let default_low = argv(&dir, "claude", low, false);
    let codex_choice = ModelChoice {
        model: Some("gpt-6-luna"),
        effort: Some(model::Effort::Medium),
    };
    let codex = argv(&codex_dir, "codex", codex_choice, false);
    for d in [&dir, &codex_dir, &src] {
        std::fs::remove_dir_all(d).expect("cleanup");
    }
    let head = ["--model", "claude-sonnet-5-5", "--effort", "high", "-p"];
    assert_eq!(full[..5], head, "{full:?}");
    assert_eq!(full[full.len() - 2], "--add-dir", "{full:?}");
    let low_head = ["--model", "claude-sonnet-5-5", "--effort", "low"];
    assert_eq!(default_low[..4], low_head);
    assert_eq!(default_low[4..], CLAUDE_ARGS);
    let codex_head = [
        "exec",
        "-m",
        "gpt-6-luna",
        "-c",
        "model_reasoning_effort=medium",
        "--json",
    ];
    assert_eq!(codex[..6], codex_head, "{codex:?}");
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

fn has_hangul(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}'))
}

/// T14.5: 연결 7종의 run 오류 params 는 키·id·숫자만 — 값에 한글 0, provider 는 그 연결의 `L_CONN_` 키.
#[test]
fn run_error_params_are_keys_without_hangul() {
    use RunErrorKind as K;
    let file = || "a.png".to_owned();
    let causes = [
        Cause::NoProvider,
        Cause::Missing,
        Cause::Timeout,
        Cause::Cancelled,
        Cause::KeyRead,
        Cause::Network,
        Cause::Busy,
        Cause::FileSize {
            file: file(),
            limit_mb: 5,
        },
        Cause::ImagePixels {
            file: file(),
            max_pixels: 40_000_000,
        },
        Cause::FileBroken { file: file() },
        Cause::Cli(K::Limit),
        Cause::Cli(K::Login),
        Cause::Cli(K::Key),
        Cause::Cli(K::Cli { detail: None }),
        Cause::Cli(K::BadEnvelope),
    ];
    let http = Http {
        key: |_| Ok(None),
        route: Route::PROD,
    };
    for c in CONNS.iter() {
        let e = run_with(&input(c.id), &|_| None, &http).expect_err("no cli, no key");
        assert_eq!(e.provider, c.label_key, "{}", c.id);
        for cause in &causes {
            let cause = cause.clone();
            let wire = serde_json::to_value(RunError { cause, ..e.clone() }.app_error());
            let wire = wire.expect("AppError serializes");
            for (k, v) in wire["params"].as_object().expect("params object") {
                let v = v.as_str().expect("string param");
                assert!(!has_hangul(v), "{} {k}={v}", c.id);
                assert!(k != "provider" || v.starts_with("L_CONN_"), "{} {v}", c.id);
                let digits = v.bytes().all(|b| b.is_ascii_digit());
                assert!(k != "limit" || digits, "{} {v}", c.id);
            }
        }
    }
}

const STDOUT: &str = "STDOUT-MARKER-run-7c1e";

/// why 는 봉투 사유·io 단계를 싣고, 프롬프트·CLI 출력 원문은 싣지 않는다.
#[test]
fn why_carries_cause_without_raw_text() {
    let Some(dir) = write("why", "claude", &ok(STDOUT)) else {
        return;
    };
    let bad = go(&dir, &input("claude"));
    let mut req = input("claude");
    req.attachments = vec![Attachment {
        source: dir.join("absent.png"),
        ext: ImageExt::Png,
        name: "absent.png".to_owned(),
    }];
    let io = go(&dir, &req);
    std::fs::remove_dir_all(&dir).expect("cleanup");
    let rows = [
        (bad, ErrorCode::BadResponse, "envelope"),
        (io, ErrorCode::Cli, "work dir prepare"),
    ];
    for (got, code, part) in rows {
        let e = got.expect_err("must fail");
        let why = e.why.clone().unwrap_or_default();
        assert_eq!(e.cause.code(), code, "{why}");
        assert_eq!(e.level(), log::Level::Error, "{why}");
        assert!(why.contains(part), "{why}");
        assert!(!why.contains(PROMPT) && !why.contains(STDOUT));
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

/// HTTP 본문에 그림으로 싣는 판정 하나(http `images` 와 jobs `Delivery::as_image` 가 함께 씀).
#[test]
fn image_ext_inline_is_false_only_for_svg() {
    use ImageExt::{Jpg, Png, Svg};
    assert_eq!([Png, Jpg, Svg].map(ImageExt::inline), [true, true, false]);
}
