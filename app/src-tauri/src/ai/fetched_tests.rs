// spec F12 T12.6(무료 목록 거르기)·T12.26(조회 모델 ID 규칙)·모델 목록 줄(실패 땐 마지막 조회값 유지·OpenAI 거르기).
use std::sync::Arc;

use super::*;
use crate::ai::fake_cli;
use crate::ai::model;
use crate::ai::run::RunInput;
use crate::error::{AppError, ErrorCode};

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

fn put_ok(id: &str, raw: &[&str]) -> Vec<&'static str> {
    put(id, owned(raw)).expect("put");
    ids(id)
}

#[test]
fn openai_keeps_gpt_and_o_digit_without_skip_words() {
    let raw = [
        "gpt-6.2-sol",
        "o3",
        "o4-mini",
        "o",
        "omni-x",
        "ox-1",
        "gpt-6-audio-preview",
        "gpt-realtime",
        "gpt-6-tts",
        "gpt-4o-transcribe",
        "gpt-image-2",
        "gpt-embedding-x",
        "o5-moderation",
        "gpt-6-search-preview",
        "text-embedding-3",
        "dall-e-3",
    ];
    assert_eq!(put_ok("openai", &raw), ["gpt-6.2-sol", "o3", "o4-mini"]);
}

#[test]
fn google_keeps_gemini_with_dialect_chars_only() {
    let raw = [
        "gemini-4-neon",
        "gemini-x:exp",
        "gemini-a/b",
        "gemini-ok_1.5",
        "gemma-4-31b",
    ];
    assert_eq!(put_ok("google", &raw), ["gemini-4-neon", "gemini-ok_1.5"]);
}

#[test]
fn openrouter_is_intersection_with_fixed_free_list() {
    let fixed: Vec<_> = catalog::models("openrouter").iter().map(|m| m.id).collect();
    let raw = [fixed[1], "other/model:free", fixed[0], "openrouter/auto"];
    let mut want = vec![fixed[0], fixed[1]];
    want.sort_unstable();
    assert_eq!(put_ok("openrouter", &raw), want);
}

#[test]
fn common_rules_drop_dash_bad_chars_and_duplicates_sorted() {
    let long = format!("claude-{}", "a".repeat(122));
    let raw = [
        "claude-z-1",
        "-claude-x",
        "claude-a 1",
        "claude-모델",
        &long,
        "claude-a-1",
        "claude-z-1",
        "gpt-6",
    ];
    assert_eq!(put_ok("anthropic", &raw), ["claude-a-1", "claude-z-1"]);
    let edge = format!("claude-{}", "a".repeat(121));
    assert_eq!(put_ok("anthropic", &[&edge]), [edge.as_str()]);
}

#[test]
fn registry_takes_http_connections_and_agy_only() {
    for id in ["claude", "codex", "nope"] {
        assert_eq!(
            put(id, owned(&["claude-a-1"])),
            Err(RefreshFail::Unsupported),
            "{id}"
        );
        assert!(ids(id).is_empty(), "{id}");
    }
}

fn effort(id: &str) -> Option<&'static str> {
    model::catalog(id).efforts.first().map(|e| e.as_str())
}

#[test]
fn validate_allows_registered_ids_for_http_only() {
    put_ok("anthropic", &["claude-new-9"]);
    let ok = model::validate("anthropic", Some("claude-new-9"), effort("anthropic")).unwrap();
    assert_eq!(ok.model, Some("claude-new-9"));
    let kept = model::normalize("anthropic", Some("claude-new-9"), None);
    assert_eq!(kept.model, Some("claude-new-9"));
    let outside = model::validate("anthropic", Some("claude-other-9"), effort("anthropic"));
    assert!(outside.is_err());
    assert_eq!(
        model::normalize("anthropic", Some("claude-other-9"), None).model,
        None
    );
    let fixed = model::validate("anthropic", Some("claude-opus-5-5"), effort("anthropic"));
    assert_eq!(fixed.unwrap().model, Some("claude-opus-5-5"));
}

#[test]
fn cli_validate_ignores_registry() {
    put_ok("anthropic", &["claude-new-9"]);
    assert!(model::validate("claude", Some("claude-new-9"), effort("claude")).is_err());
    assert_eq!(
        model::normalize("claude", Some("claude-new-9"), None).model,
        None
    );
}

fn no_key_read(_: &str) -> Result<String, Fail> {
    panic!("key read")
}

fn missing(_: &str) -> Result<String, Fail> {
    Err((RefreshFail::NoKey, "key missing".to_owned()))
}

fn locked(_: &str) -> Result<String, Fail> {
    Err((RefreshFail::Locked, "key store locked".to_owned()))
}

fn key(_: &str) -> Result<String, Fail> {
    Ok("sk-test".to_owned())
}

fn no_request(_: &'static Conn, _: &str, _: &AtomicBool) -> Result<Vec<String>, ModelsFail> {
    panic!("request sent")
}

fn claude_list(_: &'static Conn, key: &str, _: &AtomicBool) -> Result<Vec<String>, ModelsFail> {
    assert_eq!(key, "sk-test");
    Ok(owned(&["claude-b-2", "gpt-6", "claude-a-1"]))
}

fn free_list(_: &'static Conn, key: &str, _: &AtomicBool) -> Result<Vec<String>, ModelsFail> {
    assert_eq!(key, "", "openrouter list is fetched without a key");
    let fixed = catalog::models("openrouter")[0].id;
    Ok(owned(&[fixed, "other/model:free"]))
}

fn busy(_: &'static Conn, _: &str, _: &AtomicBool) -> Result<Vec<String>, ModelsFail> {
    Err(ModelsFail::Busy)
}

fn kind(r: Result<usize, Fail>) -> Result<usize, RefreshFail> {
    r.map_err(|(k, _)| k)
}

#[test]
fn refresh_without_key_or_locked_sends_nothing() {
    let cancel = AtomicBool::new(false);
    for id in ["anthropic", "openai", "google"] {
        let r = refresh_with(id, &cancel, missing, no_request);
        assert_eq!(kind(r), Err(RefreshFail::NoKey), "{id}");
        let r = refresh_with(id, &cancel, locked, no_request);
        assert_eq!(kind(r), Err(RefreshFail::Locked), "{id}");
    }
}

#[test]
fn refresh_cli_and_unknown_send_nothing() {
    let cancel = AtomicBool::new(false);
    for id in ["chatgpt", "claude", "codex", "nope"] {
        let r = refresh_with(id, &cancel, no_key_read, no_request);
        assert_eq!(kind(r), Err(RefreshFail::Unsupported), "{id}");
        assert_eq!(refresh(id, &cancel), Err(RefreshFail::Unsupported), "{id}");
    }
}

#[test]
fn refresh_success_replaces_and_failure_keeps_last_values() {
    let cancel = AtomicBool::new(false);
    let r = refresh_with("anthropic", &cancel, key, claude_list);
    assert_eq!(kind(r), Ok(2));
    assert_eq!(ids("anthropic"), ["claude-a-1", "claude-b-2"]);
    let r = refresh_with("anthropic", &cancel, key, busy);
    assert_eq!(kind(r), Err(RefreshFail::Fetch));
    assert_eq!(ids("anthropic"), ["claude-a-1", "claude-b-2"]);
    assert!(model::validate("anthropic", Some("claude-b-2"), effort("anthropic")).is_ok());
}

#[test]
fn refresh_openrouter_without_key() {
    let cancel = AtomicBool::new(false);
    let r = refresh_with("openrouter", &cancel, no_key_read, free_list);
    assert_eq!(kind(r), Ok(1));
    assert_eq!(ids("openrouter"), [catalog::models("openrouter")[0].id]);
}

#[test]
fn over_limits_change_nothing() {
    put_ok("anthropic", &["claude-a-1"]);
    let max = limits::get().model_list_max_items;
    let many: Vec<_> = (0..=max).map(|i| format!("claude-m-{i}")).collect();
    assert_eq!(put("anthropic", many), Err(RefreshFail::TooMany));
    assert_eq!(ids("anthropic"), ["claude-a-1"]);

    // 이미 고정한 1개 + 새 묶음 `rounds` 개까지는 들어가고, 한 묶음 더는 전체 상한을 넘는다.
    let rounds = (total_max() - 1) / max;
    for r in 0..rounds {
        let batch: Vec<_> = (0..max).map(|i| format!("claude-r{r}-{i}")).collect();
        assert_eq!(put("anthropic", batch), Ok(max), "round {r}");
    }
    let next: Vec<_> = (0..max).map(|i| format!("claude-last-{i}")).collect();
    assert_eq!(put("anthropic", next), Err(RefreshFail::TooMany));
    assert!(ids("anthropic")[0].starts_with(&format!("claude-r{}-", rounds - 1)));
    assert_eq!(put_ok("anthropic", &["claude-a-1"]), ["claude-a-1"]);
}

// spec F2(2026-12-16): agy 모델 목록은 CLI 에서 읽는다.

const HYDROGEN: &str = "gemini-4-hydrogen-medium";

/// CLI 출력 순서 유지, id `[A-Za-z0-9._-]` 1~64자·`-` 시작 아님 밖은 그 줄만 버림, 200개까지.
#[test]
fn agy_registry_keeps_cli_order_and_drops_bad_ids() {
    let (long, edge) = ("g".repeat(65), "g".repeat(64));
    let raw = [
        "gemini-4-neon-low",
        "gemini x",
        "-x",
        &long,
        "bad\u{1}id",
        "a/b",
        "m:1",
        "",
        "claude-opus-5-5",
        "gemini-4-neon-low",
        &edge,
    ];
    let want = ["gemini-4-neon-low", "claude-opus-5-5", edge.as_str()];
    assert_eq!(put_ok("agy", &raw), want);
    let many: Vec<_> = (0..250).map(|i| format!("m-{i}")).collect();
    assert_eq!(put("agy", many), Ok(200));
    assert_eq!((ids("agy")[0], ids("agy")[199]), ("m-0", "m-199"));
}

/// 표시 이름은 1~80자·제어 문자 없음이어야 그 줄을 받고, 이름 없음(옛 캐시)은 ID 만. HTTP 연결은 이름을 버린다.
#[test]
fn agy_names_kept_with_ids_and_bad_names_drop_the_line() {
    let named = |id: &str, n: Option<&str>| (id.to_owned(), n.map(str::to_owned));
    let (long, edge) = ("N".repeat(81), "N".repeat(80));
    let raw = vec![
        named(HYDROGEN, Some("Gemini 4 Hydrogen")),
        named("no-name", None),
        named("empty", Some("")),
        named("long", Some(&long)),
        named("ctl", Some("A\u{1b}[31m")),
        named("edge", Some(&edge)),
    ];
    assert_eq!(put_named("agy", raw), Ok(3));
    assert_eq!(ids("agy"), [HYDROGEN, "no-name", "edge"]);
    let want = BTreeMap::from([(HYDROGEN, "Gemini 4 Hydrogen".to_owned()), ("edge", edge)]);
    assert_eq!(names("agy"), want);
    put_ok("agy", &[HYDROGEN]);
    assert!(names("agy").is_empty());
    let openai = vec![named("gpt-7-zeta", Some("Zeta"))];
    assert_eq!(put_named("openai", openai), Ok(1));
    assert!(names("openai").is_empty());
}

/// 목록을 읽었으면 `CLI 기본값` 이 없고 저장값 없음·목록 밖은 기본 모델(없으면 목록 첫 모델), 비었으면 CLI 기본값.
/// validate 의 null 도 같은 값(화면 선택값 = 실행 인자). 강도는 늘 지원 안 함.
#[test]
fn agy_default_model_when_listed() {
    assert_eq!(model::normalize("agy", None, None).model, None);
    assert!(model::cli_default("agy"));
    put_ok("agy", &["gemini-4-neon-low", "gemini-4-carbon-low"]);
    assert_eq!(
        model::normalize("agy", None, None).model,
        Some("gemini-4-neon-low")
    );
    assert!(!model::cli_default("agy"));
    put_ok("agy", &["gemini-4-neon-low", HYDROGEN]);
    let null = model::validate("agy", None, None).expect("null is the default");
    assert_eq!(null.model, Some(HYDROGEN));
    let picked = model::normalize("agy", Some("gemini-4-neon-low"), None);
    assert_eq!(picked.model, Some("gemini-4-neon-low"));
    let none = model::normalize("agy", None, Some("low"));
    assert_eq!((none.model, none.effort), (Some(HYDROGEN), None));
    assert_eq!(
        model::normalize("agy", Some("gone"), None).model,
        Some(HYDROGEN)
    );
    assert_eq!(model::normalize("codex", None, None).model, None);
    assert!(model::cli_default("codex") && model::cli_default("anthropic"));
    put_ok("agy", &[]);
    assert_eq!(model::validate("agy", None, None).unwrap().model, None);
    assert!(model::cli_default("agy"));
}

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
