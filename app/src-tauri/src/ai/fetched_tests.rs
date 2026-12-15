// spec F12 T12.6(무료 목록 거르기)·T12.26(조회 모델 ID 규칙)·모델 목록 줄(실패 땐 마지막 조회값 유지·OpenAI 거르기).
use super::*;
use crate::ai::model;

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
fn registry_takes_http_connections_only() {
    for id in ["claude", "codex", "agy", "nope"] {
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
    for id in ["chatgpt", "claude", "codex", "agy", "nope"] {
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

    let total = total_max();
    let rounds = total / max;
    for r in 0..rounds - 1 {
        let batch: Vec<_> = (0..max).map(|i| format!("claude-r{r}-{i}")).collect();
        assert_eq!(put("anthropic", batch), Ok(max), "round {r}");
    }
    let next: Vec<_> = (0..max).map(|i| format!("claude-last-{i}")).collect();
    assert_eq!(put("anthropic", next), Err(RefreshFail::TooMany));
    assert!(ids("anthropic")[0].starts_with(&format!("claude-r{}-", rounds - 2)));
    assert_eq!(put_ok("anthropic", &["claude-a-1"]), ["claude-a-1"]);
}
