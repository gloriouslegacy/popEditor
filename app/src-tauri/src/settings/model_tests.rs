// 설정 개요의 조회 모델 목록·조회 실패 연결(spec F12 모델 목록 줄, T12.7, connect.md V-9).
use super::super::{AiOverview, KeyStore, Logins, SettingsStore, StatusCache, UsageCache};
use super::*;
use crate::ai::{fetched, model};
use crate::error::AppError;
use serde_json::{json, Value};

/// 키가 없는 메모리 대역(실제 키링을 읽지 않게).
struct NoKeys;

impl KeyStore for NoKeys {
    fn save(&self, _: &str, _: &str) -> Result<(), AppError> {
        Ok(())
    }
    fn last4(&self, _: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }
    fn delete(&self, _: &str) -> Result<(), AppError> {
        Ok(())
    }
}

/// 없는 데이터 폴더로 읽어 기본 설정(이 테스트는 아무것도 저장하지 않음). 상태 캐시는 첫 확인 전 그대로.
fn overview() -> AiOverview {
    let dir = std::env::temp_dir().join(format!("popeditor-model-tests-{}", std::process::id()));
    let (store, cache) = (SettingsStore::load(&dir), StatusCache::new());
    let (logins, usage) = (Logins::default(), UsageCache::new());
    let ctx = Ctx {
        store: &store,
        cache: &cache,
        keys: &NoKeys,
        logins: &logins,
        usage: &usage,
    };
    current(&ctx).expect("overview")
}

fn conn_models(ov: &AiOverview, id: &str) -> Value {
    let row = (ov.board.conns.iter()).find(|c| c.id == id).expect("conn");
    serde_json::to_value(&row.choice).expect("json")["models"].clone()
}

fn catalog(id: &str) -> Value {
    json!(model::catalog(id).models)
}

#[test]
fn t12_7_fetched_models_follow_catalog_once_by_name() {
    let raw = ["gpt-7-zeta", "gpt-6.2-sol", "gpt-6.5-nova"].map(String::from);
    fetched::put("openai", raw.to_vec()).expect("openai registry");
    fetched::put("anthropic", vec!["claude-zeta-9".into()]).expect("anthropic registry");
    let ov = overview();
    let mut openai = model::catalog("openai").models.to_vec();
    assert!(openai.contains(&"gpt-6.2-sol"));
    openai.extend(["gpt-6.5-nova", "gpt-7-zeta"]);
    assert_eq!(conn_models(&ov, "openai"), json!(openai));
    let mut anthropic = model::catalog("anthropic").models.to_vec();
    anthropic.push("claude-zeta-9");
    assert_eq!(conn_models(&ov, "anthropic"), json!(anthropic));
    for id in ["claude", "codex", "agy", "google", "openrouter"] {
        assert_eq!(conn_models(&ov, id), catalog(id), "{id}");
    }
    let claude_row = (ov.rows.iter()).find(|r| r.id == "claude").expect("row");
    assert_eq!(json!(claude_row.choice.models), catalog("claude"));
}

#[test]
fn t12_7_models_failed_reflects_session_set() {
    let failed = |ov: &AiOverview| serde_json::to_value(ov).expect("json")["modelsFailed"].clone();
    assert_eq!(failed(&overview()), json!([]));
    mark("openrouter", true);
    mark("anthropic", true);
    mark("google", false);
    assert_eq!(failed(&overview()), json!(["anthropic", "openrouter"]));
    mark("anthropic", false);
    assert_eq!(failed(&overview()), json!(["openrouter"]));
}
