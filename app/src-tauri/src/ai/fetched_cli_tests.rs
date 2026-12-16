// spec F2(2026-12-16): agy 모델 목록은 CLI 에서 읽는다.
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::super::tests::{kind, put_ok, HYDROGEN};
use super::super::{ids, names, refresh};
use super::*;
use crate::ai::run::RunInput;
use crate::ai::{discover, fake_cli, model};
use crate::error::{AppError, ErrorCode};

fn agy_dir(tag: &str, action: &str) -> Option<std::path::PathBuf> {
    fake_cli::write(&format!("fetched-{tag}"), "agy", action)
}

fn read_agy(dir: &std::path::Path, deadline: Duration) -> Result<usize, RefreshFail> {
    let dirs = [dir.to_path_buf()];
    let list = cli_list("agy").expect("agy has a list command");
    kind(refresh_cli(
        &list,
        &|cmd| discover::find(cmd, None, &dirs),
        deadline,
    ))
}

const SECS: Duration = Duration::from_secs(10);

#[test]
fn agy_models_from_fake_cli_with_fixed_args_and_no_secret_env() {
    let out = format!("{HYDROGEN}\tGemini 4 Hydrogen\ngemini-4-neon-low\tGemini 4 Neon\n");
    let Some(dir) = agy_dir("agy-ok", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(2));
    assert_eq!(ids("agy"), [HYDROGEN, "gemini-4-neon-low"]);
    assert_eq!(names("agy")[HYDROGEN], "Gemini 4 Hydrogen");
    assert_eq!(fake_cli::record(&dir, "argv.log"), "models\n");
    assert_eq!(fake_cli::record(&dir, "env.log"), "");
}

#[test]
fn agy_odd_lines_dropped_and_empty_output_leaves_cli_default() {
    let (long, name) = ("g".repeat(65), "N".repeat(81));
    let out = format!(
        "gemini ok\tSpace\n-x\tDash\n{long}\tLong\nbad\u{7}id\tCtl\nok-1\tN\u{1b}[31m\nok-2\tOK\nok-3\n\
         ok-4\t{name}\nok-5\t\n"
    );
    let Some(dir) = agy_dir("agy-odd", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(1));
    assert_eq!(ids("agy"), ["ok-2"]);
    let Some(empty) = agy_dir("agy-empty", &fake_cli::ok("")) else {
        return;
    };
    assert_eq!(read_agy(&empty, SECS), Ok(0));
    assert!(ids("agy").is_empty());
    assert_eq!(model::normalize("agy", None, None).model, None);
}

/// 실패 종료·마감 초과·미설치는 등록부를 그대로 둔다(오류 표시는 settings 가 하지 않음).
#[test]
fn agy_read_failures_keep_registry() {
    put_ok("agy", &[HYDROGEN]);
    let Some(failed) = agy_dir("agy-fail", &fake_cli::fail(1, "error: boom")) else {
        return;
    };
    assert_eq!(read_agy(&failed, SECS), Err(RefreshFail::Fetch));
    let Some(slow) = agy_dir("agy-slow", &fake_cli::slow(5)) else {
        return;
    };
    let start = std::time::Instant::now();
    assert_eq!(
        read_agy(&slow, Duration::from_millis(300)),
        Err(RefreshFail::Fetch)
    );
    assert!(start.elapsed() < Duration::from_secs(3));
    let missing = std::env::temp_dir().join("popeditor-fetched-no-agy");
    assert_eq!(read_agy(&missing, SECS), Err(RefreshFail::Fetch));
    assert_eq!(ids("agy"), [HYDROGEN]);
}

/// 등록부에 있는 id 만 `--model <id>` 로, 실행 인자 맨 앞에. 등록부 밖 id 는 E_FORMAT.
#[test]
fn agy_run_puts_registered_model_first() {
    let result = r#"{"event":"result","result":{"status":"SUCCESS","response":"{}"}}"#;
    let Some(dir) = agy_dir("agy-run", &fake_cli::ok(&format!("{result}\n"))) else {
        return;
    };
    put_ok("agy", &[HYDROGEN]);
    let format = AppError::new(
        ErrorCode::Format,
        &[("field", "model"), ("example", "L_AI_MODEL_DEFAULT")],
    );
    assert_eq!(model::validate("agy", Some("gemini-x"), None), Err(format));
    let input = RunInput {
        provider: "agy".into(),
        stdin: "prompt".into(),
        schema: "{}".into(),
        attachments: Vec::new(),
        choice: model::validate("agy", Some(HYDROGEN), None).expect("listed"),
        deadline: SECS,
        cancel: Arc::default(),
    };
    assert_eq!(fake_cli::run_in(&dir, &input).ok().as_deref(), Some("{}"));
    let argv = fake_cli::record(&dir, "argv.log");
    let want = [
        "--model",
        HYDROGEN,
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
    ];
    assert_eq!(argv.lines().collect::<Vec<_>>(), want);
}

#[test]
#[ignore = "실제 agy CLI 를 쓴다: POPEDITOR_REAL_CLI=agy"]
fn real_agy_models() {
    if std::env::var("POPEDITOR_REAL_CLI").as_deref() != Ok("agy") {
        return;
    }
    let n = refresh("agy", &AtomicBool::new(false)).expect("agy models");
    let hydrogen = names("agy").remove(HYDROGEN);
    println!("agy models ids={n} {HYDROGEN}={hydrogen:?}");
    assert_eq!(ids("agy").len(), n);
}
