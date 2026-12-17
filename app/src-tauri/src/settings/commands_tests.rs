// settings 명령 테스트(commands.rs 의 `mod tests`). 키 저장소·상태 확인은 메모리 대역, 데이터 폴더는 임시 폴더.
use super::*;
use crate::ai::{keys, Login, Plan};
use crate::error::ErrorCode;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

/// 메모리 키 저장소. 형식·끝 4자리는 실제 keys 규칙을 쓴다.
#[derive(Default)]
struct FakeKeys {
    map: Mutex<BTreeMap<String, String>>,
    fail_next_save: AtomicBool,
    /// 이 id 의 last4 읽기를 실패시킨다(자격 증명 읽기 실패 대역).
    fail_last4: Mutex<Option<&'static str>>,
    /// last4 호출 수(기본 status 도 last4 한 번이라 키링 조회 수).
    reads: AtomicUsize,
}

impl FakeKeys {
    /// 명령을 거치지 않고 키를 심는다.
    fn plant(&self, id: &str, key: &str) {
        self.map
            .lock()
            .unwrap()
            .insert(id.to_owned(), key.to_owned());
    }
}

impl KeyStore for FakeKeys {
    fn save(&self, id: &str, key: &str) -> Result<(), AppError> {
        keys::validate(key)?;
        if self.fail_next_save.swap(false, Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Keystore, &[]));
        }
        self.map
            .lock()
            .unwrap()
            .insert(id.to_owned(), key.to_owned());
        Ok(())
    }

    fn last4(&self, id: &str) -> Result<Option<String>, AppError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if *self.fail_last4.lock().unwrap() == Some(id) {
            return Err(AppError::new(ErrorCode::Keystore, &[]));
        }
        Ok(self.map.lock().unwrap().get(id).map(|k| keys::last4(k)))
    }

    fn delete(&self, id: &str) -> Result<(), AppError> {
        self.map.lock().unwrap().remove(id);
        Ok(())
    }
}

/// 상태 확인 대역: 첫 확인 전(snapshot None)에서 시작해 refresh 횟수를 센다.
#[derive(Default)]
struct FakeStatus {
    rows: Mutex<Option<Vec<StatusRow>>>,
    refreshes: AtomicUsize,
}

impl Status for FakeStatus {
    fn snapshot(&self) -> Option<Vec<StatusRow>> {
        self.rows.lock().unwrap().clone()
    }

    fn refresh(&self) -> Vec<StatusRow> {
        self.refreshes.fetch_add(1, Ordering::SeqCst);
        let rows: Vec<StatusRow> = ai::PROVIDERS
            .iter()
            .map(|p| StatusRow {
                id: p.spec().id,
                installed: true,
                login: Login::LoggedIn,
                plan: Plan::Paid,
                image_input: p.spec().image_input,
            })
            .collect();
        *self.rows.lock().unwrap() = Some(rows.clone());
        rows
    }

    fn refresh_now(&self) -> Vec<StatusRow> {
        self.refresh()
    }
}

/// 테스트마다 다른 데이터 폴더(끝나면 지움). 상태 캐시는 refresh 하지 않는다(실제 CLI 를 띄우지 않음)
/// → 늘 첫 확인 전.
struct Fixture {
    dir: PathBuf,
    store: SettingsStore,
    cache: StatusCache,
    keys: FakeKeys,
    logins: Logins,
    usage: UsageCache,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-settings-cmd-{pid}-{name}"));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        std::fs::create_dir_all(&dir).expect("create test dir");
        Self {
            store: SettingsStore::load(&dir),
            cache: StatusCache::new(),
            keys: FakeKeys::default(),
            logins: Logins::default(),
            usage: UsageCache::fake(dir.clone(), chrono::Utc::now),
            dir,
        }
    }

    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            store: &self.store,
            cache: &self.cache,
            keys: &self.keys,
            logins: &self.logins,
            usage: &self.usage,
        }
    }

    fn file(&self) -> String {
        std::fs::read_to_string(self.dir.join("settings.json")).unwrap_or_default()
    }

    /// 데이터 폴더를 지워 이후 settings 쓰기를 실패시킨다(E_SAVE).
    fn break_dir(&self) {
        std::fs::remove_dir_all(&self.dir).expect("remove data dir");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if !self.dir.exists() {
            return;
        }
        if let Err(e) = std::fs::remove_dir_all(&self.dir) {
            eprintln!("test dir cleanup failed {}: {e}", self.dir.display());
        }
    }
}

fn conn<'a>(ov: &'a AiOverview, id: &str) -> &'a dto::ConnRowDto {
    let conns = &ov.board.conns;
    conns.iter().find(|r| r.id == id).expect("conn row")
}

fn save_failed() -> AppError {
    AppError::new(ErrorCode::Save, &[("path", "settings.json")])
}

#[test]
fn delete_key_writes_no_settings() {
    let f = Fixture::new("delete-key");
    save_key(&f.ctx(), "anthropic", "sk-cmd-test-a9c0").expect("saved");
    f.break_dir();
    let ov = delete_key(&f.ctx(), "anthropic").expect("no write needed");
    assert_eq!(conn(&ov, "anthropic").key_last4, None);
    assert!(!f.dir.exists(), "no settings write");
}

#[test]
fn settings_write_failure_is_e_save_error_with_cause() {
    let f = Fixture::new("order-savefail");
    f.break_dir();
    let order = ["codex", "claude", "agy"].map(str::to_owned);
    let err = set_order(&f.ctx(), order.to_vec()).expect_err("write fails");
    assert_eq!(err, save_failed());
    assert_eq!(err.level(), Level::Error, "종단이 ERROR 로 남김");
    assert!(err.cause().is_some_and(|c| c.contains("kind=")), "{err:?}");
}

/// 다른 행의 키 읽기 실패는 명령을 막지 않고 그 행만 키 없음으로 보인다.
#[test]
fn key_read_failure_hides_only_that_row() {
    let f = Fixture::new("readfail-row");
    f.keys.plant("openai", "sk-cmd-test-77aa");
    *f.keys.fail_last4.lock().unwrap() = Some("openai");
    let ov = save_key(&f.ctx(), "anthropic", "sk-cmd-test-1c2d").expect("saved");
    assert_eq!(conn(&ov, "anthropic").key_last4.as_deref(), Some("1c2d"));
    assert_eq!(conn(&ov, "openai").key_last4, None);
    let order = ["codex", "claude", "agy"].map(str::to_owned).to_vec();
    let ov = set_order(&f.ctx(), order).expect("ordered");
    assert_eq!(conn(&ov, "openai").key_last4, None);
    assert_eq!(ov.order, ["codex", "claude", "agy"]);
}

/// 첫 확인 전 get 은 snapshot 대신 refresh 를 거쳐(기다려) 확인 결과로 만든다. 확인 뒤에는 다시 확인하지 않는다.
#[test]
fn get_before_first_check_refreshes_then_uses_snapshot() {
    let f = Fixture::new("get-refresh");
    let status = FakeStatus::default();
    let ctx = Ctx {
        cache: &status,
        ..f.ctx()
    };
    let ov = get(&ctx).expect("overview");
    assert_eq!(status.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(ov.board.conn_badge.state, "conn");
    assert_eq!(ov.board.auto, Some("claude"));
    assert_eq!(conn(&ov, "claude").state, Some("connected"));
    get(&ctx).expect("overview");
    assert_eq!(status.refreshes.load(Ordering::SeqCst), 1, "uses snapshot");
}

#[test]
fn keystore_failure_is_e_keystore() {
    let f = Fixture::new("keystore");
    f.keys.fail_next_save.store(true, Ordering::SeqCst);
    let err = save_key(&f.ctx(), "anthropic", "sk-cmd-test-fa11").expect_err("failed");
    assert_eq!(err, AppError::new(ErrorCode::Keystore, &[]));
    let ov = current(&f.ctx()).expect("overview");
    assert_eq!(conn(&ov, "anthropic").key_last4, None);
}

/// (키 잠김, 끝 4자리, 직접 선택).
fn key_view<'a>(ov: &'a AiOverview, id: &str) -> (bool, Option<&'a str>, bool) {
    let r = conn(ov, id);
    (r.key_locked, r.key_last4.as_deref(), r.direct)
}

/// (claude 구독 상태·점, 자동 대상).
fn claude_view(ov: &AiOverview) -> (Option<&str>, Option<&str>, Option<&str>) {
    let r = conn(ov, "claude");
    (r.state, r.lamp, ov.board.auto)
}

/// 창 닫음 → 잠김(CLI 구독은 계정 로그인이라 그대로 사용 가능)·저장/삭제 거부(창 없음) → `settings_unlock_keys` 뒤 정상.
/// 실제 `ai::keys` 와 잠김 흉내(이 스레드만)를 쓴다.
#[test]
fn t2_8_closed_window_locks_keys_until_unlock_command() {
    let _store = keys::tests::store_lock();
    let f = Fixture::new("locked");
    let status = FakeStatus::default();
    let ctx = Ctx {
        cache: &status,
        keys: &OsKeys,
        ..f.ctx()
    };
    save_key(&ctx, "anthropic", "sk-cmd-test-10cd").expect("saved");

    crate::platform::cred_test_lock(false);
    let locked = (true, None, false);
    let cli_ok = (Some("connected"), Some("green"), Some("claude"));
    for ov in [get(&ctx), unlock_keys(&ctx)] {
        let ov = ov.expect("refusal is not an error");
        assert_eq!(key_view(&ov, "anthropic"), locked);
        assert_eq!(key_view(&ov, "openai"), (false, None, false));
        assert_eq!(claude_view(&ov), cli_ok);
    }

    // 창이 뜨면 풀리도록 두고, 거부가 창을 띄우지 않았음을 잠김이 남은 것으로 확인한다.
    crate::platform::cred_test_lock(true);
    for result in [
        save_key(&ctx, "anthropic", "sk-cmd-test-2222"),
        save_key(&ctx, "openai", "sk-cmd-test-3333"),
        delete_key(&ctx, "anthropic"),
    ] {
        let err = result.expect_err("locked");
        assert_eq!(err, AppError::new(ErrorCode::Keystore, &[]));
    }
    assert_eq!(key_view(&current(&ctx).unwrap(), "anthropic"), locked);

    let ov = unlock_keys(&ctx).expect("unlocked");
    assert_eq!(key_view(&ov, "anthropic"), (false, Some("10cd"), true));
    assert_eq!(claude_view(&ov), cli_ok);
    let ov = save_key(&ctx, "anthropic", "sk-cmd-test-4444").expect("save works");
    assert_eq!(conn(&ov, "anthropic").key_last4.as_deref(), Some("4444"));
    let ov = delete_key(&ctx, "anthropic").expect("delete works");
    assert_eq!(conn(&ov, "anthropic").key_last4, None);
}

/// 저장한 키가 없으면 잠긴 저장소라도 잠김으로 보이지 않고, 저장이 창을 띄운다(거절하면 E_KEYSTORE).
#[test]
fn t2_8_locked_store_without_keys_prompts_on_save() {
    let _store = keys::tests::store_lock();
    let f = Fixture::new("locked-empty");
    let ctx = Ctx {
        keys: &OsKeys,
        ..f.ctx()
    };
    crate::platform::cred_test_lock(false);
    assert!(!conn(&current(&ctx).unwrap(), "anthropic").key_locked);
    let err = save_key(&ctx, "anthropic", "sk-cmd-test-5555").expect_err("refused");
    assert_eq!(err, AppError::new(ErrorCode::Keystore, &[]));
    crate::platform::cred_test_lock(true);
    let ov = save_key(&ctx, "anthropic", "sk-cmd-test-6666").expect("accepted");
    assert_eq!(conn(&ov, "anthropic").key_last4.as_deref(), Some("6666"));
    delete_key(&ctx, "anthropic").expect("cleanup");
}

#[test]
fn t2_3_sentinel_key_absent_from_dto_and_settings_file() {
    let f = Fixture::new("sentinel");
    let key = "popeditor-dto-test-SENTINEL-7c1d";
    save_key(&f.ctx(), "anthropic", key).expect("saved");
    let order = ["codex", "claude", "agy"].map(str::to_owned);
    let ov = set_order(&f.ctx(), order.to_vec()).expect("settings written");
    let wire = serde_json::to_string(&ov).expect("serializes");
    assert!(!wire.contains(key) && !wire.contains("SENTINEL"), "{wire}");
    assert!(wire.contains(r#""keyLast4":"7c1d""#), "{wire}");
    let file = f.file();
    assert!(!file.contains("auth"), "v2 file has no auth: {file}");
    assert!(!file.contains("SENTINEL"), "{file}");
    assert!(!file.contains("7c1d"), "{file}");
}

#[test]
fn before_first_check_conn_badge_and_conns_are_checking() {
    let f = Fixture::new("checking");
    let ov = serde_json::to_value(current(&f.ctx()).expect("overview")).unwrap();
    assert_eq!(ov["connBadge"]["state"], "checking");
    assert_eq!(ov["auto"], serde_json::Value::Null);
    let order = serde_json::json!(["claude", "codex", "agy"]);
    assert_eq!(ov["order"], order);
    let all = serde_json::json!(["low", "medium", "high", "xhigh", "max"]);
    let first = serde_json::json!({
        "id": "claude", "group": "sub", "transport": "cli", "state": "checking", "lamp": "gray",
        "auto": false, "direct": false, "keyLast4": null, "keyLocked": false, "imageInput": true,
        "choice": {
            "model": "claude-sonnet-5-5", "cliDefault": false, "effort": "high",
            "models": ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5", "claude-fable-5-2"],
            "efforts": all,
            "effortsByModel": {
                "claude-opus-5-5": all, "claude-sonnet-5-5": all,
                "claude-haiku-5-5": all, "claude-fable-5-2": all,
            },
            "shorts": {
                "claude-opus-5-5": "Opus", "claude-sonnet-5-5": "Sonnet",
                "claude-haiku-5-5": "Haiku", "claude-fable-5-2": "Fable",
            },
        },
    });
    assert_eq!(ov["conns"][0], first);
    let ids: Vec<_> = (0..3).map(|i| ov["conns"][i]["id"].clone()).collect();
    assert_eq!(ids, ["claude", "codex", "agy"]);
}

/// 화면 값 한 번에 키링 조회는 키링 항목을 가진 연결 4개당 한 번,
/// 읽을 수 있는 API 키만 끝 4자리를 한 번 더 읽는다.
#[test]
fn build_reads_each_keyring_entry_once() {
    let f = Fixture::new("key-reads");
    current(&f.ctx()).expect("overview");
    assert_eq!(f.keys.reads.swap(0, Ordering::SeqCst), 4);
    let ov = save_key(&f.ctx(), "anthropic", "sk-cmd-test-4e5f").expect("saved");
    assert_eq!(f.keys.reads.load(Ordering::SeqCst), 5);
    assert_eq!(conn(&ov, "anthropic").key_last4.as_deref(), Some("4e5f"));
}

#[test]
fn inputs_are_checked_at_command_boundary() {
    let f = Fixture::new("inputs");
    let long = "k".repeat(MAX_KEY_BYTES + 1);
    let err = save_key(&f.ctx(), "anthropic", &long).expect_err("too long");
    assert_eq!(Err(err), keys::validate(&long));
    let unknown = format_error("id", "anthropic");
    for id in ["gemini", "claude", "codex", "agy"] {
        let err = save_key(&f.ctx(), id, "k-1234").expect_err("not a key connection");
        assert_eq!(err, unknown, "{id}");
    }
    assert_eq!(delete_key(&f.ctx(), "codex").expect_err("old id"), unknown);
    assert_eq!(delete_key(&f.ctx(), "x").expect_err("unknown id"), unknown);
    let order = vec!["claude".to_owned(); 17];
    let err = format_error("order", r#"["claude","codex","agy"]"#);
    assert_eq!(set_order(&f.ctx(), order).expect_err("long"), err);
}

/// T2.9: 명령 직접 호출 — 목록 밖 모델·지원하지 않는 강도는 E_FORMAT, 파일을 쓰지 않는다.
#[test]
fn t2_9_set_model_outside_catalog_is_e_format() {
    use model_commands::set_model;
    let f = Fixture::new("model-format");
    let c = f.ctx();
    let (model_err, effort_err) = (
        format_error("model", "L_AI_MODEL_DEFAULT"),
        format_error("effort", "low"),
    );
    assert_eq!(
        set_model(&c, "claude", Some("opus"), Some("low")).unwrap_err(),
        model_err
    );
    let sonnet = Some("claude-sonnet-5-5");
    assert_eq!(
        set_model(&c, "claude", sonnet, Some("ultra")).unwrap_err(),
        effort_err
    );
    assert_eq!(
        set_model(&c, "claude", sonnet, None).unwrap_err(),
        effort_err
    );
    let no_effort = set_model(&c, "openrouter", None, Some("low")).unwrap_err();
    assert_eq!(no_effort, format_error("effort", "null"));
    let outside = set_model(&c, "openrouter", Some("claude-sonnet-5-5"), None).unwrap_err();
    assert_eq!(outside, model_err);
    let unknown = set_model(&c, "gemini", None, None).unwrap_err();
    assert_eq!(unknown, format_error("id", "claude"));
    assert_eq!(f.file(), "", "nothing written");
    f.break_dir();
    let err = set_model(&c, "claude", Some("claude-opus-5-5"), Some("max")).unwrap_err();
    assert_eq!(err, save_failed());
}

/// T2.9: 각 연결 행에 현재 모델·강도와 카탈로그(claude 기본 행은 위 checking 테스트). 저장하면 그 값이 행에 보이고
/// 재시작(새 Store) 뒤에도 같다.
#[test]
fn t2_9_overview_conns_carry_choice_and_catalog() {
    use crate::ai::model::Effort;
    use serde_json::json;
    let f = Fixture::new("model-overview");
    let ov = current(&f.ctx()).expect("overview");
    let agy = serde_json::to_value(&conn(&ov, "agy").choice).unwrap();
    let none = json!({"model":null,"cliDefault":true,"effort":null,"models":[],"efforts":[],
        "effortsByModel":{},"shorts":{}});
    assert_eq!(agy, none);
    let sonnet = Some("claude-sonnet-5-5");
    let ov = model_commands::set_model(&f.ctx(), "claude", sonnet, Some("high")).expect("saved");
    let saved = serde_json::to_value(&conn(&ov, "claude").choice).unwrap();
    assert_eq!(
        (&saved["model"], &saved["effort"]),
        (&json!(sonnet), &json!("high"))
    );
    let reloaded = SettingsStore::load(&f.dir).get().choice("claude");
    assert_eq!(
        (reloaded.model, reloaded.effort),
        (sonnet, Some(Effort::High))
    );
}

/// T14.5: settings 오류 params 는 키·id·숫자만 — 값에 한글 0, provider 는 conn 표의 `L_CONN_` 키.
#[test]
fn settings_error_params_are_keys_without_hangul() {
    let f = Fixture::new("params-keys");
    let long = "k".repeat(MAX_KEY_BYTES + 1);
    let opened = |_: &str| -> std::io::Result<()> { panic!("opened") };
    let errors = [
        save_key(&f.ctx(), "anthropic", &long).expect_err("too long"),
        login_commands::open_login("https://example.com/", opened).expect_err("rejected"),
        super::login_session::send_code(&Logins::default(), "claude", "abc")
            .expect_err("no session"),
    ];
    let hangul = |c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}');
    let providers: Vec<_> = (errors.iter())
        .map(|e| serde_json::to_value(e).expect("serializes")["params"].clone())
        .inspect(|p| assert!(!p.to_string().chars().any(hangul), "{p}"))
        .filter_map(|p| p.get("provider").cloned())
        .collect();
    assert_eq!(providers, ["L_CONN_OPENROUTER", "L_CONN_CLAUDE"]);
}

#[path = "conn_tests.rs"]
mod conn;
#[path = "key_leak_tests.rs"]
mod key_leak;
#[path = "login_tests.rs"]
mod login;
#[path = "login_session_tests.rs"]
mod login_session;
#[path = "usage_flush_tests.rs"]
mod usage_flush;
