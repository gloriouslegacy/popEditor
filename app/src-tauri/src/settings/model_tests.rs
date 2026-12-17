// 설정 개요의 조회 모델 목록·조회 실패 연결(spec F12 모델 목록 줄, T12.7, connect.md V-9).
use std::collections::BTreeMap;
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
/// 목록을 읽었으면 `CLI 기본값` 선택지가 없고 저장값이 없으면 기본 바탕·강도, 바탕 표시 이름은 shorts 로(F18).
/// 마지막 조회값 파일은 CLI id·이름 그대로.
#[test]
fn agy_list_and_names_use_registry_flow_and_read_failure_is_not_marked() {
    let dir = TempDir::new("agy");
    let raw = [
        ("gemini-4-neon-low", "Gemini 4 Neon (Low)"),
        (HYDROGEN, "Gemini 4 Hydrogen (Medium)"),
    ];
    let named = || raw.map(|(i, n)| (i.to_owned(), Some(n.to_owned())));
    let ov = (dir.refresh("agy", |id| fetched::put_named(id, named().to_vec()))).expect("overview");
    let got = choice(&ov, "agy");
    let bases = json!(["gemini-4-neon", "gemini-4-hydrogen"]);
    assert_eq!(
        (&got["models"], &got["model"], &got["effort"]),
        (&bases, &json!("gemini-4-hydrogen"), &json!("medium"))
    );
    assert_eq!(got["cliDefault"], false);
    assert_eq!(got["shorts"]["gemini-4-hydrogen"], "Gemini 4 Hydrogen");
    let cache: Value =
        serde_json::from_slice(&fs::read(dir.path.join("models-cache.json")).expect("cache"))
            .expect("cache json");
    assert_eq!(cache["lists"]["agy"]["ids"], json!(raw.map(|r| r.0)));
    assert_eq!(
        cache["lists"]["agy"]["names"]["gemini-4-neon-low"],
        "Gemini 4 Neon (Low)"
    );
    let ov = (dir.refresh("agy", |_| Err(RefreshFail::Fetch))).expect("overview");
    assert_eq!(
        choice(&ov, "agy")["shorts"]["gemini-4-hydrogen"],
        "Gemini 4 Hydrogen"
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
    assert_eq!(got["models"], json!(["gemini-4-hydrogen", "gemini-4-neon"]));
    assert_eq!(got["shorts"], json!({"gemini-4-neon": "Neon"}));
    let old = json!({"v": 1, "lists": {"agy": {"at": at, "ids": [HYDROGEN]}}});
    fs::write(dir.path.join("models-cache.json"), old.to_string()).expect("write");
    let got = choice(
        &with_ctx(&dir.path, |c| current(c).expect("overview")),
        "agy",
    );
    assert_eq!(
        (&got["models"], &got["shorts"]),
        (&json!(["gemini-4-hydrogen"]), &json!({}))
    );
}

/// 화면 선택값(choice 의 바탕·강도)의 원래 CLI id 는 늘 실제 실행 인자(`--model <id>`)와 같고, 그 값을 요청으로
/// 보내도 같다(F18): 저장 없음·고른 값·기본 모델이 없는 목록·빈 목록.
#[test]
fn agy_shown_choice_matches_run_args() {
    let dir = TempDir::new("agy-args");
    with_ctx(&dir.path, |c| {
        let check = |ov: Overview| {
            let shown = choice(&ov.expect("overview"), "agy");
            let run = model::args("agy", &c.store.get().choice("agy"));
            let (m, e) = (shown["model"].as_str(), shown["effort"].as_str());
            let effort = serde_json::from_value(shown["effort"].clone()).expect("effort");
            let id = m.and_then(|m| fetched::cli_id("agy", m, effort));
            let want = id.map(|id| ["--model", id].map(OsString::from).to_vec());
            assert_eq!(want.unwrap_or_default(), run, "{shown}");
            assert_eq!(shown["cliDefault"], run.is_empty());
            let request = model::args("agy", &model::validate("agy", m, e).expect("request"));
            assert_eq!(request, run, "{shown}");
        };
        check(current(c));
        fetched::put("agy", vec!["gemini-4-neon-low".into(), HYDROGEN.into()]).expect("list");
        check(current(c));
        check(set_model(
            c,
            "agy",
            Some("gemini-4-hydrogen"),
            Some("medium"),
        ));
        check(set_model(c, "agy", Some("gemini-4-neon"), Some("low")));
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

/// T18.4(백엔드): 옛 agy 저장값(원래 CLI id·강도 null)은 바탕 + 그 강도(그 바탕에 없으면 낮춤)로 읽고,
/// agy 목록이 비면 null·null. 읽기는 settings.json 을 다시 쓰지 않는다.
#[test]
fn t18_4_agy_old_saved_id_reads_as_base_without_rewrite() {
    let dir = TempDir::new("agy-old");
    let cache = |ids: &[&str]| {
        let body = json!({"v": 1, "lists": {"agy": {"at": "2026-12-17T00:00:00Z", "ids": ids}}});
        fs::write(dir.path.join("models-cache.json"), body.to_string()).expect("write cache");
    };
    let old = json!({"formatVersion": 2, "ai": {"models": {"agy": {"model": "gemini-4-carbon-xhigh", "effort": null}}}});
    fs::write(dir.path.join("settings.json"), old.to_string()).expect("write");
    let read = || {
        choice(
            &with_ctx(&dir.path, |c| current(c).expect("overview")),
            "agy",
        )
    };
    cache(&["gemini-4-carbon-low", "gemini-4-carbon-high", HYDROGEN]);
    let got = read();
    assert_eq!(
        (&got["model"], &got["effort"]),
        (&json!("gemini-4-carbon"), &json!("high"))
    );
    cache(&[]);
    let got = read();
    assert_eq!(
        (&got["model"], &got["effort"]),
        (&Value::Null, &Value::Null)
    );
    let saved = fs::read_to_string(dir.path.join("settings.json")).expect("read");
    assert_eq!(saved, old.to_string());
}

/// T18.2(DTO): 연결마다 effortsByModel 키 = models. agy 는 바탕마다 그 바탕 강도(강도 없는 바탕 빈 배열)·shorts 는
/// 꼬리 뗀 바탕 이름, claude·HTTP 는 카탈로그 모델 항목 강도(카탈로그에 없는 등록부 모델은 공통),
/// codex 는 CLI 가 준 강도·모르면 공통.
#[test]
fn t18_2_choice_efforts_by_model_per_connection() {
    let raw = [
        ("gemini-4-carbon-low", "Gemini 4 Carbon (Low)"),
        ("gemini-4-carbon-medium", "Gemini 4 Carbon (Medium)"),
        ("gemini-4-carbon-high", "Gemini 4 Carbon (High)"),
        ("gemini-flash", "Gemini Flash"),
    ];
    let named = raw.map(|(i, n)| (i.to_owned(), Some(n.to_owned())));
    fetched::put_named("agy", named.to_vec()).expect("agy list");
    fetched::put("google", vec!["gemini-9-zeta".into()]).expect("google registry");
    let ov = overview();
    for c in CONNS.iter() {
        let got = choice(&ov, c.id);
        let keys: Vec<_> = got["effortsByModel"]
            .as_object()
            .expect("map")
            .keys()
            .collect();
        let mut models: Vec<_> = got["models"].as_array().expect("models").iter().collect();
        models.sort_by_key(|m| m.as_str());
        assert_eq!(json!(keys), json!(models), "{}", c.id);
    }
    let (low_high, low_xhigh) = (
        json!(["low", "medium", "high"]),
        json!(["low", "medium", "high", "xhigh"]),
    );
    let agy = choice(&ov, "agy");
    let want = json!({"gemini-4-carbon": low_high, "gemini-flash": []});
    assert_eq!(agy["effortsByModel"], want);
    assert_eq!(agy["shorts"]["gemini-4-carbon"], "Gemini 4 Carbon");
    let google = json!({"gemini-4-carbon": low_high, "gemini-4-neon": low_xhigh,
        "gemini-4-hydrogen": low_xhigh, "gemini-9-zeta": low_high});
    assert_eq!(choice(&ov, "google")["effortsByModel"], google);
    let all = json!(["low", "medium", "high", "xhigh", "max"]);
    assert_eq!(
        choice(&ov, "claude")["effortsByModel"]["claude-sonnet-5-5"],
        all
    );
    let openrouter = choice(&ov, "openrouter")["effortsByModel"].clone();
    assert!(openrouter
        .as_object()
        .expect("map")
        .values()
        .all(|e| e == &json!([])));
    let codex = choice(&ov, "codex")["effortsByModel"].clone();
    assert!(codex.as_object().expect("map").values().all(|e| e == &all));
    use model::Effort::{High, Low};
    let read = BTreeMap::from([("gpt-6-luna", vec![Low, High])]);
    let got = super::super::dto::efforts_by_model("codex", &["gpt-6-luna", "gpt-9"], &read);
    assert_eq!(
        json!(got),
        json!({"gpt-6-luna": ["low", "high"], "gpt-9": all})
    );
}

/// T18.6: 모든 연결·모델에서 DTO effortsByModel 의 강도 = 저장·요청 경계 validate 가 받는 강도(codex 는 CLI 가 준
/// 강도가 없을 때 — 있으면 경계는 공통 강도를 받고 실행 때 낮춤, spec F2 66행).
#[test]
fn t18_6_efforts_by_model_matches_validate() {
    let raw = ["gemini-4-neon-low", "gemini-4-neon-xhigh", "gemini-flash"];
    fetched::put_named("agy", raw.map(|i| (i.to_owned(), None)).to_vec()).expect("agy list");
    fetched::put("google", vec!["gemini-9-zeta".into()]).expect("google registry");
    let ov = overview();
    let all = ["low", "medium", "high", "xhigh", "max"];
    for c in CONNS.iter() {
        let got = choice(&ov, c.id)["effortsByModel"].clone();
        for (m, shown) in got.as_object().expect("map") {
            for e in all {
                let ok = model::validate(c.id, Some(m), Some(e)).is_ok();
                assert_eq!(
                    ok,
                    shown.as_array().expect("efforts").contains(&json!(e)),
                    "{} {m} {e}",
                    c.id
                );
            }
        }
    }
}

/// T18.6(저장 경계): agy 는 목록에 있는 바탕·그 바탕의 강도만, 목록이 없으면 null·null 만 — 그 밖 E_FORMAT.
#[test]
fn t18_6_set_model_agy_rejects_effort_outside_base_and_base_outside_list() {
    let dir = TempDir::new("agy-set");
    with_ctx(&dir.path, |c| {
        let carbon = Some("gemini-4-carbon");
        let model = ("model", "L_AI_MODEL_DEFAULT");
        let effort = ("effort", "low");
        let check = |m: Option<&str>, e: Option<&str>, want: Option<(&str, &str)>| {
            let got = set_model(c, "agy", m, e).err();
            assert_eq!(got, want.map(|(f, x)| format_error(f, x)), "{m:?} {e:?}");
        };
        fetched::put("agy", Vec::new()).expect("empty list");
        check(None, None, None);
        check(carbon, None, Some(model));
        check(None, Some("high"), Some(("effort", "null")));
        let raw = ["low", "medium", "high"].map(|e| format!("gemini-4-carbon-{e}"));
        fetched::put("agy", raw.to_vec()).expect("carbon list");
        check(carbon, Some("xhigh"), Some(effort));
        check(carbon, None, Some(effort));
        check(Some("gemini-4-neon"), Some("low"), Some(model));
        check(carbon, Some("high"), None);
    });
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
