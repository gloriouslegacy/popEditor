// spec F12 T12.6(무료 목록 거르기)·T12.26(조회 모델 ID 규칙)·모델 목록 줄(실패 땐 마지막 조회값 유지·OpenAI 거르기).
use super::*;
use crate::ai::model;

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

pub(super) fn put_ok(id: &str, raw: &[&str]) -> Vec<&'static str> {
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
fn registry_takes_http_connections_agy_and_codex_only() {
    for id in ["claude", "nope"] {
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
        Some("claude-sonnet-5-5")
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

pub(super) fn kind(r: Result<usize, Fail>) -> Result<usize, RefreshFail> {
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
    for id in ["chatgpt", "claude", "nope"] {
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

pub(super) const HYDROGEN: &str = "gemini-4-hydrogen-medium";
pub(super) const HYDROGEN_BASE: &str = "gemini-4-hydrogen";

/// CLI 출력 순서 유지, id `[A-Za-z0-9._-]` 1~64자·`-` 시작 아님·`gemini-` 시작·`orchestrator` 없음 밖은 그 줄만 버림,
/// 200개까지(규칙 밖 줄은 200개에 세지 않음).
#[test]
fn agy_registry_keeps_cli_order_and_drops_bad_ids() {
    let g = |n| format!("gemini-{}", "g".repeat(n));
    let (long, edge) = (g(58), g(57));
    let raw = [
        "gemini-4-neon-low",
        "gemini x",
        "-x",
        &long,
        "gemini-bad\u{1}id",
        "gemini-a/b",
        "gemini-m:1",
        "",
        "claude-opus-5-5",
        "gemini-pro-orchestrator-neon",
        "gemini-4-neon-low",
        &edge,
    ];
    let want = ["gemini-4-neon", edge.as_str()];
    assert_eq!(put_ok("agy", &raw), want);
    let mut many: Vec<_> = (0..250).map(|i| format!("gemini-m-{i}")).collect();
    many.insert(0, "gemini-pro-orchestrator".to_owned());
    assert_eq!(put("agy", many), Ok(200));
    let got = ids("agy");
    assert_eq!((got[0], got[199]), ("gemini-m-0", "gemini-m-199"));
}

/// 표시 이름은 1~80자·제어 문자 없음이어야 그 줄을 받고, 이름 없음(옛 캐시)은 ID 만. HTTP 연결은 이름을 버린다.
#[test]
fn agy_names_kept_with_ids_and_bad_names_drop_the_line() {
    let named = |id: &str, n: Option<&str>| (id.to_owned(), n.map(str::to_owned));
    let (long, edge) = ("N".repeat(81), "N".repeat(80));
    let raw = vec![
        named(HYDROGEN, Some("Gemini 4 Hydrogen")),
        named("gemini-no-name", None),
        named("gemini-empty", Some("")),
        named("gemini-long", Some(&long)),
        named("gemini-ctl", Some("A\u{1b}[31m")),
        named("gemini-edge", Some(&edge)),
    ];
    assert_eq!(put_named("agy", raw), Ok(3));
    assert_eq!(ids("agy"), [HYDROGEN_BASE, "gemini-no-name", "gemini-edge"]);
    let want = BTreeMap::from([
        (HYDROGEN_BASE, "Gemini 4 Hydrogen".to_owned()),
        ("gemini-edge", edge),
    ]);
    assert_eq!(names("agy"), want);
    put_ok("agy", &[HYDROGEN]);
    assert!(names("agy").is_empty());
    let openai = vec![named("gpt-7-zeta", Some("Zeta"))];
    assert_eq!(put_named("openai", openai), Ok(1));
    assert!(names("openai").is_empty());
}

/// 목록을 읽었으면 `CLI 기본값` 이 없고 저장값 없음·목록 밖은 기본 바탕(없으면 목록 첫 바탕), 비었으면 CLI 기본값.
/// validate 의 모델 null 은 E_FORMAT(example 기본 바탕, 목록이 없으면 null 만 받음). 강도는 그 바탕에 있는 것만(T18.3).
#[test]
fn agy_default_model_when_listed() {
    assert_eq!(model::normalize("agy", None, None).model, None);
    assert!(model::cli_default("agy"));
    put_ok("agy", &["gemini-4-neon-low", "gemini-4-carbon-low"]);
    assert_eq!(
        model::normalize("agy", None, None).model,
        Some("gemini-4-neon")
    );
    assert!(!model::cli_default("agy"));
    put_ok("agy", &["gemini-4-neon-low", HYDROGEN]);
    let params = [("field", "model"), ("example", HYDROGEN_BASE)];
    let null = crate::error::AppError::new(crate::error::ErrorCode::Format, &params);
    assert_eq!(model::validate("agy", None, Some("medium")), Err(null));
    let picked = model::normalize("agy", Some("gemini-4-neon"), None);
    assert_eq!(picked.model, Some("gemini-4-neon"));
    let low = model::normalize("agy", None, Some("low"));
    let medium = Some(model::Effort::Medium);
    assert_eq!((low.model, low.effort), (Some(HYDROGEN_BASE), medium));
    assert_eq!(
        model::normalize("agy", Some("gone"), None).model,
        Some(HYDROGEN_BASE)
    );
    assert!(model::cli_default("anthropic"));
    put_ok("agy", &[]);
    assert_eq!(model::validate("agy", None, None).unwrap().model, None);
    assert!(model::cli_default("agy"));
}

/// T18.3: agy 등록부는 CLI id 그대로 두고 ids·names·efforts 는 바탕으로(CLI 출력 순), `cli_id` 는 원래 id,
/// `stored`(캐시 파일용)는 CLI id·이름 그대로. 다른 연결은 나누지 않는다.
#[test]
fn t18_3_agy_registry_reads_as_bases_and_keeps_cli_ids() {
    use model::Effort::{High, Low, Medium};
    let named = |id: &str, n: &str| (id.to_owned(), Some(n.to_owned()));
    let raw = vec![
        named("gemini-4-carbon-high", "Gemini 4 Carbon (High)"),
        named("gemini-flash", "Gemini Flash"),
        named("gemini-4-carbon-low", "Gemini 4 Carbon (Low)"),
        ("gemini-4-neon-medium".to_owned(), None),
    ];
    assert_eq!(put_named("agy", raw), Ok(4));
    assert_eq!(
        ids("agy"),
        ["gemini-4-carbon", "gemini-flash", "gemini-4-neon"]
    );
    let want = BTreeMap::from([
        ("gemini-4-carbon", "Gemini 4 Carbon".to_owned()),
        ("gemini-flash", "Gemini Flash".to_owned()),
    ]);
    assert_eq!(names("agy"), want);
    let want = BTreeMap::from([
        ("gemini-4-carbon", vec![Low, High]),
        ("gemini-4-neon", vec![Medium]),
    ]);
    assert_eq!(efforts("agy"), want);
    let carbon_low = cli_id("agy", "gemini-4-carbon", Some(Low));
    assert_eq!(carbon_low, Some("gemini-4-carbon-low"));
    assert_eq!(cli_id("agy", "gemini-4-carbon", Some(Medium)), None);
    assert_eq!(cli_id("agy", "gemini-4-carbon", None), None);
    assert_eq!(cli_id("agy", "gemini-flash", None), Some("gemini-flash"));
    assert_eq!(cli_id("agy", "gemini-4-carbon-high", Some(High)), None);
    let (list, stored_names) = stored("agy");
    let cli = [
        "gemini-4-carbon-high",
        "gemini-flash",
        "gemini-4-carbon-low",
        "gemini-4-neon-medium",
    ];
    assert_eq!(list, cli);
    assert_eq!(
        stored_names["gemini-4-carbon-high"],
        "Gemini 4 Carbon (High)"
    );
    assert_eq!(stored_names.len(), 3);
    assert_eq!(put_ok("openai", &["gpt-7-zeta-high"]), ["gpt-7-zeta-high"]);
    assert_eq!(cli_id("openai", "gpt-7-zeta", Some(High)), None);
}
