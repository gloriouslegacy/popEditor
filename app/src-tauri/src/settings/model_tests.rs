// 설정 개요의 조회 모델 목록·조회 실패 연결(spec F12 모델 목록 줄, T12.7, connect.md V-9).
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, MutexGuard};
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
/// 연결별 조회 락이 전역이라, 병렬 테스트가 같은 연결을 겹쳐 `busy` 로 빠지지 않게 조회 테스트끼리 차례로 돈다.
struct TempDir {
    path: PathBuf,
    _serial: MutexGuard<'static, ()>,
}

impl TempDir {
    fn new(name: &str) -> Self {
        static SERIAL: Mutex<()> = Mutex::new(());
        let serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-model-refresh-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self {
            path: dir,
            _serial: serial,
        }
    }

    /// 조회 대역 `refresh` 로 명령 본체를 부른다.
    fn refresh(&self, id: &str, refresh: impl FnOnce(&str) -> Fetched) -> Overview {
        with_ctx(&self.path, |c| refresh_models(c, id, refresh).1)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.path) {
            eprintln!("test dir cleanup failed {}: {e}", self.path.display());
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
fn refresh_rejects_ids_without_registry_without_fetching() {
    let dir = TempDir::new("reject");
    for id in ["claude", "nope", "", "OPENAI", "AGY"] {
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
        serde_json::from_slice(&fs::read(dir.path.join("models-cache.json")).expect("cache"))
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
    assert!(!dir.path.join("models-cache.json").exists());
}

const HYDROGEN: &str = "gemini-4-hydrogen-medium";

fn choice(ov: &AiOverview, id: &str) -> Value {
    let row = (ov.board.conns.iter()).find(|c| c.id == id).expect("conn");
    serde_json::to_value(&row.choice).expect("json")
}

/// spec F2(2026-12-16): agy 목록·표시 이름도 등록부·마지막 조회값 파일로 가고, 읽기 실패는 조회 실패로 표시하지 않는다.
/// 목록을 읽었으면 `CLI 기본값` 선택지가 없고 저장값이 없으면 기본 모델, 표시 이름은 shorts 로.
#[test]
fn agy_list_and_names_use_registry_flow_and_read_failure_is_not_marked() {
    let dir = TempDir::new("agy");
    let raw = ["gemini-4-neon-low", HYDROGEN];
    let named = || raw.map(|i| (i.to_owned(), Some(format!("{i} name"))));
    let ov = (dir.refresh("agy", |id| fetched::put_named(id, named().to_vec()))).expect("overview");
    let got = choice(&ov, "agy");
    assert_eq!(
        (&got["models"], &got["model"]),
        (&json!(raw), &json!(HYDROGEN))
    );
    assert_eq!(got["cliDefault"], false);
    assert_eq!(got["shorts"][HYDROGEN], format!("{HYDROGEN} name"));
    let cache: Value =
        serde_json::from_slice(&fs::read(dir.path.join("models-cache.json")).expect("cache"))
            .expect("cache json");
    assert_eq!(cache["lists"]["agy"]["ids"], json!(raw));
    assert_eq!(
        cache["lists"]["agy"]["names"]["gemini-4-neon-low"],
        "gemini-4-neon-low name"
    );
    let ov = (dir.refresh("agy", |_| Err(RefreshFail::Fetch))).expect("overview");
    assert_eq!(
        choice(&ov, "agy")["shorts"][HYDROGEN],
        format!("{HYDROGEN} name")
    );
    assert_eq!(failed(&ov), json!([]));
}

/// 옛 캐시 꼴(이름 없음)도 읽히고 화면은 ID 를 쓴다. 새 꼴의 이름도 같은 검사(규칙 밖 이름이면 그 줄 버림).
#[test]
fn agy_cache_old_shape_without_names_and_bad_names_dropped() {
    let dir = TempDir::new("agy-cache");
    let at = "2026-12-16T00:00:00Z";
    let lists = json!({"v": 1, "lists": {
        "agy": {"at": at, "ids": [HYDROGEN, "gemini-4-neon-low", "gemini-bad-name"],
                "names": {"gemini-4-neon-low": "Neon", "gemini-bad-name": "x\u{7}"}},
    }});
    fs::write(dir.path.join("models-cache.json"), lists.to_string()).expect("write");
    let got = choice(
        &with_ctx(&dir.path, |c| current(c).expect("overview")),
        "agy",
    );
    assert_eq!(got["models"], json!([HYDROGEN, "gemini-4-neon-low"]));
    assert_eq!(got["shorts"], json!({"gemini-4-neon-low": "Neon"}));
    let old = json!({"v": 1, "lists": {"agy": {"at": at, "ids": [HYDROGEN]}}});
    fs::write(dir.path.join("models-cache.json"), old.to_string()).expect("write");
    let got = choice(
        &with_ctx(&dir.path, |c| current(c).expect("overview")),
        "agy",
    );
    assert_eq!(
        (&got["models"], &got["shorts"]),
        (&json!([HYDROGEN]), &json!({}))
    );
}

/// 화면 선택값(choice.model)은 늘 실제 실행 인자(`--model <id>`)와 같다: null 저장·목록 밖·고른 값·기본 모델이 없는 목록·빈 목록.
#[test]
fn agy_shown_choice_matches_run_args() {
    let dir = TempDir::new("agy-args");
    with_ctx(&dir.path, |c| {
        let check = |ov: Overview| {
            let shown = choice(&ov.expect("overview"), "agy");
            let run = model::args("agy", &c.store.get().choice("agy"));
            let request = model::args("agy", &model::validate("agy", None, None).unwrap());
            let args = |m: &Value| {
                m.as_str()
                    .map(|m| ["--model", m].map(OsString::from).to_vec())
            };
            assert_eq!(args(&shown["model"]).unwrap_or_default(), run, "{shown}");
            assert_eq!(shown["cliDefault"], run.is_empty());
            assert_eq!(request.is_empty(), run.is_empty());
        };
        check(current(c));
        fetched::put("agy", vec!["gemini-4-neon-low".into(), HYDROGEN.into()]).expect("list");
        check(set_model(c, "agy", None, None));
        check(set_model(c, "agy", Some("gemini-4-neon-low"), None));
        fetched::put("agy", vec!["gemini-4-carbon-low".into()]).expect("list without default");
        check(current(c));
        fetched::put("agy", Vec::new()).expect("empty list");
        check(current(c));
    });
}

/// T18.1(백엔드): claude 는 `CLI 기본값` 없음 — 새 설정 Sonnet·높음, 옛 저장값 null 은 Sonnet(강도는 옛 값),
/// 저장 명령의 모델 null 은 E_FORMAT(쓰지 않음).
#[test]
fn t18_1_claude_choice_is_sonnet_high_and_null_rejected() {
    let sonnet = json!("claude-sonnet-5-5");
    let got = choice(&overview(), "claude");
    assert_eq!(
        (&got["model"], &got["effort"], &got["cliDefault"]),
        (&sonnet, &json!("high"), &json!(false))
    );
    let dir = TempDir::new("claude-null");
    let old = json!({"formatVersion": 2, "ai": {"models": {"claude": {"model": null, "effort": "medium"}}}});
    fs::write(dir.path.join("settings.json"), old.to_string()).expect("write");
    with_ctx(&dir.path, |c| {
        let got = choice(&current(c).expect("overview"), "claude");
        assert_eq!((&got["model"], &got["effort"]), (&sonnet, &json!("medium")));
        let null = set_model(c, "claude", None, Some("high")).err();
        assert_eq!(null, Some(format_error("model", "claude-sonnet-5-5")));
    });
    let saved = fs::read_to_string(dir.path.join("settings.json")).expect("read");
    assert_eq!(saved, old.to_string());
}

#[test]
fn refresh_without_request_is_not_a_failure() {
    let dir = TempDir::new("skipped");
    let cases = [
        ("anthropic", RefreshFail::NoKey),
        ("google", RefreshFail::Locked),
        ("openai", RefreshFail::Unsupported),
    ];
    for (id, fail) in cases {
        let ov = dir.refresh(id, |_| Err(fail)).expect("overview");
        assert_eq!(conn_models(&ov, id), catalog(id), "{id}");
        assert_eq!(failed(&ov), json!([]), "{id}");
    }
}

/// 같은 연결 조회가 도는 동안 겹친 호출은 조회 없이 바로 돌아오고, 다른 연결은 막히지 않는다.
#[test]
fn refresh_same_connection_overlap_returns_without_fetching() {
    let dir = TempDir::new("busy");
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let calls = AtomicUsize::new(0);
    let count = |_: &str| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(0)
    };
    thread::scope(|s| {
        let first = s.spawn(|| {
            dir.refresh("openrouter", move |_| {
                started_tx.send(()).expect("started");
                // 겹친 호출이 기다리면 여기서 풀려 그 호출이 조회해 아래 검사가 실패한다(멈추지 않음).
                release_rx.recv_timeout(Duration::from_secs(5)).ok();
                Err(RefreshFail::Fetch)
            })
        });
        started_rx.recv().expect("first running");
        let ov = dir.refresh("openrouter", count).expect("overview");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(failed(&ov), json!([]));
        dir.refresh("anthropic", count).expect("other connection");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        release_tx.send(()).expect("release");
        first.join().expect("first").expect("first overview");
    });
}
