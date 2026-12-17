// spec F2: agy(2026-12-16)·codex(2026-12-17) 모델 목록은 CLI 에서 읽는다.
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::super::tests::{kind, put_ok, HYDROGEN, HYDROGEN_BASE};
use super::super::{efforts, ids, names, refresh, stored};
use super::*;
use crate::ai::run::RunInput;
use crate::ai::{discover, fake_cli, model};
use crate::error::{AppError, ErrorCode};

fn agy_dir(tag: &str, action: &str) -> Option<std::path::PathBuf> {
    fake_cli::write(&format!("fetched-{tag}"), "agy", action)
}

fn read_cli(id: &str, dir: &std::path::Path, deadline: Duration) -> Result<usize, RefreshFail> {
    let dirs = [dir.to_path_buf()];
    let list = cli_list(id).expect("has a list command");
    let locate = |cmd: &str| discover::find(cmd, None, &dirs);
    kind(refresh_cli(&list, &locate, deadline))
}

fn read_agy(dir: &std::path::Path, deadline: Duration) -> Result<usize, RefreshFail> {
    read_cli("agy", dir, deadline)
}

const SECS: Duration = Duration::from_secs(10);

#[test]
fn agy_models_from_fake_cli_with_fixed_args_and_no_secret_env() {
    let out = format!("{HYDROGEN}\tGemini 4 Hydrogen\ngemini-4-neon-low\tGemini 4 Neon\n");
    let Some(dir) = agy_dir("agy-ok", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(2));
    assert_eq!(ids("agy"), [HYDROGEN_BASE, "gemini-4-neon"]);
    assert_eq!(names("agy")[HYDROGEN_BASE], "Gemini 4 Hydrogen");
    assert_eq!(fake_cli::record(&dir, "argv.log"), "models\n");
    assert_eq!(fake_cli::record(&dir, "env.log"), "");
}

#[test]
fn agy_odd_lines_dropped_and_empty_output_leaves_cli_default() {
    let (long, name) = (format!("gemini-{}", "g".repeat(58)), "N".repeat(81));
    let out = format!(
        "gemini- ok\tSpace\n{long}\tLong\ngemini-bad\u{7}id\tCtl\ngemini-1\tN\u{1b}[31m\ngemini-2\tOK\n\
         gemini-3\ngemini-4\t{name}\ngemini-5\t\n"
    );
    let Some(dir) = agy_dir("agy-odd", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(1));
    assert_eq!(ids("agy"), ["gemini-2"]);
    let Some(empty) = agy_dir("agy-empty", &fake_cli::ok("")) else {
        return;
    };
    assert_eq!(read_agy(&empty, SECS), Ok(0));
    assert!(ids("agy").is_empty());
    assert_eq!(model::normalize("agy", None, None).model, None);
}

/// agy 는 `gemini-` 로 시작하고 `orchestrator` 가 없는 id 만 CLI 출력 순서대로 받고, 하나도 없으면 빈 목록(CLI 기본값).
#[test]
fn agy_keeps_gemini_ids_without_orchestrator_in_cli_order() {
    let out = "gemini-4-neon-high\tNeon\ngemini-pro-orchestrator\tOrch\n\
               gemini-pro-orchestrator-neon\tOrch Neon\nclaude-opus-5-5-high\tOpus\n";
    let Some(dir) = agy_dir("agy-gemini", &fake_cli::ok(out)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(1));
    assert_eq!(ids("agy"), ["gemini-4-neon"]);
    let none = "claude-opus-5-5-high\tOpus\nmodel-x\tX\n";
    let Some(dir) = agy_dir("agy-no-gemini", &fake_cli::ok(none)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(0));
    assert!(ids("agy").is_empty());
}

/// 200개 자르기 전에 연결별 규칙을 적용한다 — 앞 220줄이 비 gemini 여도 뒤쪽 gemini 가 남고, 빼는 낱말은 대소문자 무시.
#[test]
fn agy_keep_applies_before_200_cap_and_skip_ignores_case() {
    let mut out: String = (0..220).map(|i| format!("model-{i}\tM\n")).collect();
    out.push_str("gemini-pro-Orchestrator\tOrch\ngemini-a\tA\ngemini-b\tB\n");
    let Some(dir) = agy_dir("agy-late-gemini", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(2));
    assert_eq!(ids("agy"), ["gemini-a", "gemini-b"]);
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
    assert_eq!(ids("agy"), [HYDROGEN_BASE]);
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
        choice: model::validate("agy", Some(HYDROGEN_BASE), Some("medium")).expect("listed"),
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

fn codex_dir(tag: &str, action: &str) -> Option<std::path::PathBuf> {
    fake_cli::write(&format!("fetched-{tag}"), "codex", action)
}

fn read_codex(dir: &std::path::Path) -> Result<usize, RefreshFail> {
    read_cli("codex", dir, SECS)
}

fn codex_item(slug: &str, name: &str, visibility: &str, efforts: &[&str]) -> String {
    let levels: Vec<_> = (efforts.iter())
        .map(|e| format!(r#"{{"effort":"{e}","description":"d"}}"#))
        .collect();
    format!(
        r#"{{"slug":"{slug}","display_name":"{name}","visibility":"{visibility}","supported_reasoning_levels":[{}]}}"#,
        levels.join(",")
    )
}

fn codex_json(items: &[String]) -> String {
    format!(
        r#"{{"client_version":"0.178.0","models":[{}]}}"#,
        items.join(",")
    )
}

/// 숨김은 빼고 받은 순서대로, 표시 이름·지원 강도(같은 값은 한 번만)를 함께 둔다. 인자는 `debug models` 둘.
#[test]
fn codex_models_from_fake_cli_with_names_and_unique_efforts() {
    use model::Effort::*;
    let out = codex_json(&[
        codex_item(
            "gpt-6.2-sol",
            "GPT-6.2-Sol",
            "list",
            &["high", "low", "high"],
        ),
        codex_item("codex-auto-review", "Auto Review", "hide", &["low"]),
        codex_item(
            "gpt-6-luna",
            "GPT-6-Luna",
            "list",
            &["low", "medium", "max"],
        ),
    ]);
    let Some(dir) = codex_dir("codex-ok", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_codex(&dir), Ok(2));
    assert_eq!(ids("codex"), ["gpt-6.2-sol", "gpt-6-luna"]);
    assert_eq!(names("codex")["gpt-6-luna"], "GPT-6-Luna");
    let want = BTreeMap::from([
        ("gpt-6.2-sol", vec![High, Low]),
        ("gpt-6-luna", vec![Low, Medium, Max]),
    ]);
    assert_eq!(efforts("codex"), want);
    assert_eq!(fake_cli::record(&dir, "argv.log"), "debug\nmodels\n");
    assert_eq!(fake_cli::record(&dir, "env.log"), "");
    assert!(efforts("agy").is_empty());
}

/// slug 는 agy 목록과 같은 규칙으로 거르고(argv 로 감), 겹친 slug 는 첫 번째만.
#[test]
fn codex_rule_breaking_slugs_dropped() {
    let out = codex_json(&[
        codex_item("-m", "Dash", "list", &[]),
        codex_item("gpt 6", "Space", "list", &[]),
        codex_item(&"g".repeat(65), "Long", "list", &[]),
        codex_item("gpt-6-luna", "GPT-6-Luna", "list", &[]),
        codex_item("gpt-6-luna", "Duplicate", "list", &[]),
    ]);
    let Some(dir) = codex_dir("codex-rules", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_codex(&dir), Ok(1));
    assert_eq!(names("codex")["gpt-6-luna"], "GPT-6-Luna");
}

/// stdout 상한은 codex 전용 4MiB(agy 1MiB 보다 큼). 넘으면 등록부 그대로.
#[test]
fn codex_output_cap_is_its_own() {
    let pad = "a".repeat(2 << 20);
    let item = codex_item("gpt-6-luna", "GPT-6-Luna", "list", &[]);
    let out = format!(r#"{{"pad":"{pad}","models":[{item}]}}"#);
    let Some(big) = codex_dir("codex-2mib", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_codex(&big), Ok(1));
    let over = limits::get().codex_model_list_max_bytes + 1;
    let Some(dir) = codex_dir("codex-over", &format!("head -c {over} /dev/zero")) else {
        return;
    };
    assert_eq!(read_codex(&dir), Err(RefreshFail::Fetch));
    assert_eq!(ids("codex"), ["gpt-6-luna"]);
}

/// 깨진 JSON·빈 목록·숨김뿐·실패 종료는 오류 표시 없이 등록부 그대로(agy 와 달리 빈 목록도 실패).
#[test]
fn codex_broken_or_empty_output_keeps_registry() {
    put_ok("codex", &["gpt-6-luna"]);
    let hidden = codex_json(&[codex_item("a", "A", "hide", &[])]);
    let outputs = [r#"{"models":[{"slug":"a""#, "", &codex_json(&[]), &hidden];
    for (i, out) in outputs.iter().enumerate() {
        let Some(dir) = codex_dir(&format!("codex-bad{i}"), &fake_cli::ok(out)) else {
            return;
        };
        assert_eq!(read_codex(&dir), Err(RefreshFail::Fetch), "{out}");
    }
    let Some(failed) = codex_dir("codex-fail", &fake_cli::fail(1, "error: boom")) else {
        return;
    };
    assert_eq!(read_codex(&failed), Err(RefreshFail::Fetch));
    assert_eq!(ids("codex"), ["gpt-6-luna"]);
}

/// 마감 초과는 프로세스를 끝내고 등록부 그대로.
#[test]
fn codex_deadline_keeps_registry() {
    put_ok("codex", &["gpt-6-luna"]);
    let Some(slow) = codex_dir("codex-slow", &fake_cli::slow(5)) else {
        return;
    };
    let start = std::time::Instant::now();
    let late = read_cli("codex", &slow, Duration::from_millis(300));
    assert_eq!(late, Err(RefreshFail::Fetch));
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_eq!(ids("codex"), ["gpt-6-luna"]);
}

/// 200개를 넘는 목록은 앞에서 200개만.
#[test]
fn codex_long_list_keeps_first_200() {
    let items: Vec<_> = (0..450)
        .map(|i| codex_item(&format!("gpt-{i}"), "GPT", "list", &[]))
        .collect();
    let Some(dir) = codex_dir("codex-long", &fake_cli::ok(&codex_json(&items))) else {
        return;
    };
    assert_eq!(read_codex(&dir), Ok(200));
    let got = ids("codex");
    assert_eq!((got[0], got[199]), ("gpt-0", "gpt-199"));
}

/// 이름에 양방향 제어·영폭 문자가 든 항목은 버린다(agy·codex 같은 규칙).
#[test]
fn names_with_bidi_or_zero_width_dropped() {
    let out = "gemini-a\tA\u{202E}B\ngemini-b\tB\u{200B}\ngemini-c\tC\n";
    let Some(dir) = agy_dir("agy-bidi", &fake_cli::ok(out)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(1));
    assert_eq!(ids("agy"), ["gemini-c"]);
    let out = codex_json(&[
        codex_item("gpt-a", "A\u{202E}B", "list", &[]),
        codex_item("gpt-b", "B\u{200B}", "list", &[]),
        codex_item("gpt-c", "C", "list", &[]),
    ]);
    let Some(dir) = codex_dir("codex-bidi", &fake_cli::ok(&out)) else {
        return;
    };
    assert_eq!(read_codex(&dir), Ok(1));
    assert_eq!(ids("codex"), ["gpt-c"]);
}

/// 숨은 서식 문자(아랍 글자 표시·BOM·태그 문자)가 든 이름도 버리고, 한글 이름은 남긴다.
#[test]
fn names_with_hidden_format_chars_dropped() {
    let out =
        "gemini-a\tA\u{061C}\ngemini-b\t\u{FEFF}B\ngemini-c\tC\u{E0041}\ngemini-d\t제미니 프로\n";
    let Some(dir) = agy_dir("agy-hidden", &fake_cli::ok(out)) else {
        return;
    };
    assert_eq!(read_agy(&dir, SECS), Ok(1));
    assert_eq!(ids("agy"), ["gemini-d"]);
    assert_eq!(names("agy")["gemini-d"], "제미니 프로");
}

#[test]
#[ignore = "실제 agy CLI 를 쓴다: POPEDITOR_REAL_CLI=agy"]
fn real_agy_models() {
    if std::env::var("POPEDITOR_REAL_CLI").as_deref() != Ok("agy") {
        return;
    }
    let n = refresh("agy", &AtomicBool::new(false)).expect("agy models");
    let hydrogen = names("agy").remove(HYDROGEN_BASE);
    println!("agy models ids={n} {HYDROGEN_BASE}={hydrogen:?}");
    assert_eq!(stored("agy").0.len(), n);
}
