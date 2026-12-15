// 설정 개요의 조회 모델 목록·조회 실패 연결(spec F12 모델 목록 줄, T12.7, connect.md V-9).
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use super::super::{AiOverview, KeyStore};
use super::*;
use crate::ai::model;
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

/// 데이터 폴더 `dir` 의 설정으로 f 를 부른다. 상태 캐시는 첫 확인 전 그대로.
fn with_ctx<R>(dir: &Path, f: impl FnOnce(&Ctx) -> R) -> R {
    let (store, cache) = (SettingsStore::load(dir), StatusCache::new());
    let (logins, usage) = (Logins::default(), UsageCache::new());
    f(&Ctx {
        store: &store,
        cache: &cache,
        keys: &NoKeys,
        logins: &logins,
        usage: &usage,
    })
}

/// 없는 데이터 폴더로 읽어 기본 설정(이 테스트는 아무것도 저장하지 않음).
fn overview() -> AiOverview {
    let dir = std::env::temp_dir().join(format!("popeditor-model-tests-{}", std::process::id()));
    with_ctx(&dir, |c| current(c).expect("overview"))
}

/// 테스트마다 다른 데이터 폴더(조회 성공은 마지막 조회값 파일을 쓴다). 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-model-refresh-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    /// 조회 대역 `refresh` 로 명령 본체를 부른다.
    fn refresh(&self, id: &str, refresh: impl FnOnce(&str) -> Fetched) -> Overview {
        with_ctx(&self.0, |c| refresh_models(c, id, refresh).1)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

type Fetched = Result<usize, RefreshFail>;

fn failed(ov: &AiOverview) -> Value {
    serde_json::to_value(ov).expect("json")["modelsFailed"].clone()
}

fn has_model(ov: &AiOverview, id: &str, model: &str) -> bool {
    conn_models(ov, id)
        .as_array()
        .expect("models")
        .contains(&json!(model))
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
    assert_eq!(failed(&overview()), json!([]));
    mark("openrouter", true);
    mark("anthropic", true);
    mark("google", false);
    assert_eq!(failed(&overview()), json!(["anthropic", "openrouter"]));
    mark("anthropic", false);
    assert_eq!(failed(&overview()), json!(["openrouter"]));
}

#[test]
fn refresh_rejects_non_http_ids_without_fetching() {
    let dir = TempDir::new("reject");
    for id in ["claude", "codex", "agy", "nope", "", "OPENAI"] {
        let got = dir.refresh(id, |_| panic!("fetched for {id:?}"));
        assert_eq!(
            got.err(),
            Some(format_error("provider", "anthropic")),
            "{id:?}"
        );
    }
    assert_eq!(failed(&overview()), json!([]));
}

#[test]
fn t12_7_refresh_success_updates_registry_cache_and_clears_failed() {
    let dir = TempDir::new("success");
    mark("openai", true);
    let ov = (dir.refresh("openai", |id| fetched::put(id, vec!["gpt-7-zeta".into()])))
        .expect("overview");
    assert!(has_model(&ov, "openai", "gpt-7-zeta"));
    assert_eq!(failed(&ov), json!([]));
    let cache: Value =
        serde_json::from_slice(&fs::read(dir.0.join("models-cache.json")).expect("cache"))
            .expect("cache json");
    assert_eq!(cache["lists"]["openai"]["ids"], json!(["gpt-7-zeta"]));
}

#[test]
fn t12_7_refresh_failure_keeps_last_list_and_marks_failed() {
    let dir = TempDir::new("failure");
    fetched::put("openai", vec!["gpt-7-zeta".into()]).expect("last list");
    for fail in [
        RefreshFail::Fetch,
        RefreshFail::TooMany,
        RefreshFail::KeyRead,
    ] {
        mark("openai", false);
        let ov = dir.refresh("openai", |_| Err(fail)).expect("overview");
        assert!(has_model(&ov, "openai", "gpt-7-zeta"), "{fail:?}");
        assert_eq!(failed(&ov), json!(["openai"]), "{fail:?}");
    }
    assert!(!dir.0.join("models-cache.json").exists());
}

#[test]
fn refresh_without_request_is_not_a_failure() {
    let dir = TempDir::new("skipped");
    let cases = [
        ("anthropic", RefreshFail::NoKey),
        ("google", RefreshFail::Locked),
        ("chatgpt", RefreshFail::Unsupported),
    ];
    for (id, fail) in cases {
        let ov = dir.refresh(id, |_| Err(fail)).expect("overview");
        assert_eq!(conn_models(&ov, id), catalog(id), "{id}");
        assert_eq!(failed(&ov), json!([]), "{id}");
    }
}

/// 같은 연결 동시 호출은 차례로 조회한다(둘째는 첫째가 끝날 때까지 기다림).
#[test]
fn refresh_same_connection_runs_one_at_a_time() {
    static RUNNING: AtomicUsize = AtomicUsize::new(0);
    static MAX: AtomicUsize = AtomicUsize::new(0);
    let slow = |_: &str| {
        let now = RUNNING.fetch_add(1, Ordering::SeqCst) + 1;
        MAX.fetch_max(now, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(100));
        RUNNING.fetch_sub(1, Ordering::SeqCst);
        Err(RefreshFail::Fetch)
    };
    thread::scope(|s| {
        for n in 0..2 {
            s.spawn(move || TempDir::new(&format!("serial-{n}")).refresh("openrouter", slow));
        }
    });
    assert_eq!(MAX.load(Ordering::SeqCst), 1);
}
