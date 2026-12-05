// settings 명령: `settings_*` 6개와 화면 DTO `AiOverview`(spec F2). 명령 본체는 Tauri 없이 부를 수 있는 내부 함수.
// 키 원문은 DTO 타입에 칸이 없다(끝 4자리만, 확인 때 저장소에서 계산). 로그에는 키를 넣지 않는다.
use std::collections::BTreeMap;
use std::time::Instant;

use log::Level;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::{check_id, format_error, AuthMode, SettingsStore};
use crate::ai::{self, keys, AuthKind, Badge, Dot, Login, Plan, StatusCache, StatusRow};
use crate::error::AppError;

/// 명령 경계 사전 검사: 키 바이트 상한(글자 수·공백 규칙은 `keys::validate`).
const MAX_KEY_BYTES: usize = 4096;
/// keys 의 E_FORMAT 예시와 같은 문구(원문 없이 고정).
const KEY_EXAMPLE: &str = "1~512자, 공백 없이";

/// 설정 창 전체. 첫 확인 전이면 rows 의 login `checking`·dot `gray`, badge `checking`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AiOverview {
    rows: Vec<ProviderRowDto>,
    order: Vec<String>,
    /// `checking` | `none` | `provider`(기본 제공자 id 는 `default_provider`).
    badge: &'static str,
    default_provider: Option<&'static str>,
}

/// 제공자 한 행(기능 표 순서). login `loggedIn`|`expired`|`loggedOut`|`checkFailed`|`checking`,
/// plan `free`|`paid`|`unknown`, auth `account`|`apiKey`, dot `green`|`yellow`|`red`|`gray`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProviderRowDto {
    id: &'static str,
    display_name: &'static str,
    installed: bool,
    login: &'static str,
    plan: &'static str,
    image_input: bool,
    auth: AuthMode,
    /// 키 없음 = None. 4자 이하 키는 빈 문자열(전부 가림).
    key_last4: Option<String>,
    dot: &'static str,
}

/// 키 저장소 경계. 실제는 `ai::keys`, 테스트는 메모리 대역(ai::keys 테스트와 같은 저장소 target 을 다투지 않게).
trait KeyStore {
    fn save(&self, id: &str, key: &str) -> Result<(), AppError>;
    fn last4(&self, id: &str) -> Result<Option<String>, AppError>;
    fn delete(&self, id: &str) -> Result<(), AppError>;
}

struct OsKeys;

impl KeyStore for OsKeys {
    fn save(&self, id: &str, key: &str) -> Result<(), AppError> {
        keys::save(id, key).map(drop)
    }

    fn last4(&self, id: &str) -> Result<Option<String>, AppError> {
        Ok(keys::load(id)?.map(|k| keys::last4(&k)))
    }

    fn delete(&self, id: &str) -> Result<(), AppError> {
        keys::delete(id)
    }
}

/// 명령 한 번이 쓰는 상태.
struct Ctx<'a> {
    store: &'a SettingsStore,
    cache: &'a StatusCache,
    keys: &'a dyn KeyStore,
}

type Overview = Result<AiOverview, AppError>;

/// 설정 창 열기. 첫 확인이 진행 중이면 끝날 때까지 기다린다.
#[tauri::command]
pub(crate) async fn settings_get(app: AppHandle) -> Overview {
    blocking(app, "get", get).await
}

/// 다시 확인(마지막 확인 뒤 3초 안이면 캐시, StatusCache 가 처리).
#[tauri::command]
pub(crate) async fn settings_recheck(app: AppHandle) -> Overview {
    blocking(app, "recheck", recheck).await
}

#[tauri::command]
pub(crate) fn settings_set_order(
    store: State<'_, SettingsStore>,
    cache: State<'_, StatusCache>,
    order: Vec<String>,
) -> Overview {
    let started = Instant::now();
    let ctx = format!("count={}", order.len());
    let result = set_order(&os_ctx(&store, &cache), order);
    finish("set_order", Level::Info, ctx, started, result)
}

/// mode `account`|`apiKey`. 키가 없으면 API 키 방식 거부(E_FORMAT field=`auth`).
#[tauri::command]
pub(crate) fn settings_set_auth(
    store: State<'_, SettingsStore>,
    cache: State<'_, StatusCache>,
    id: String,
    mode: String,
) -> Overview {
    let started = Instant::now();
    let ctx = format!("provider={:?} mode={:?}", short(&id), short(&mode));
    let result = set_auth(&os_ctx(&store, &cache), &id, &mode);
    finish("set_auth", Level::Info, ctx, started, result)
}

/// 키 저장. 성공해도 인증 방식은 바꾸지 않는다. 저장 실패 E_KEYSTORE.
#[tauri::command]
pub(crate) fn settings_save_key(
    store: State<'_, SettingsStore>,
    cache: State<'_, StatusCache>,
    id: String,
    key: String,
) -> Overview {
    let started = Instant::now();
    let ctx = format!("provider={:?}", short(&id));
    let result = save_key(&os_ctx(&store, &cache), &id, &key);
    finish("save_key", Level::Info, ctx, started, result)
}

/// 키 삭제. 그 제공자가 API 키 방식이었으면 계정 로그인으로 되돌려 저장(쓰기 실패 E_SAVE).
#[tauri::command]
pub(crate) fn settings_delete_key(
    store: State<'_, SettingsStore>,
    cache: State<'_, StatusCache>,
    id: String,
) -> Overview {
    let started = Instant::now();
    let ctx = format!("provider={:?}", short(&id));
    let result = delete_key(&os_ctx(&store, &cache), &id);
    finish("delete_key", Level::Info, ctx, started, result)
}

/// 확인을 기다리는 명령: 블로킹 스레드에서 상태를 꺼내 실행한다.
async fn blocking(app: AppHandle, op: &'static str, f: fn(&Ctx) -> Overview) -> Overview {
    let started = Instant::now();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let (store, cache) = (app.state::<SettingsStore>(), app.state::<StatusCache>());
        f(&os_ctx(&store, &cache))
    })
    .await
    .unwrap_or_else(|e| panic!("settings {op} task failed: {e}"));
    finish(op, Level::Debug, String::new(), started, result)
}

fn os_ctx<'a>(store: &'a SettingsStore, cache: &'a StatusCache) -> Ctx<'a> {
    Ctx {
        store,
        cache,
        keys: &OsKeys,
    }
}

fn finish(op: &str, level: Level, ctx: String, started: Instant, result: Overview) -> Overview {
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(o) => {
            log::log!(target: "settings", level, "{op} result=ok {ctx} badge={} ms={ms}", o.badge)
        }
        Err(e) => {
            log::log!(target: "settings", level, "{op} result=rejected {ctx} err={e} ms={ms}")
        }
    }
    result
}

/// 로그용 사용자 문자열 앞 16자.
fn short(s: &str) -> String {
    s.chars().take(16).collect()
}

fn get(c: &Ctx) -> Overview {
    let rows = c.cache.snapshot().unwrap_or_else(|| c.cache.refresh());
    build(c, Some(&rows))
}

fn recheck(c: &Ctx) -> Overview {
    build(c, Some(&c.cache.refresh()))
}

/// 길이 16 초과·모르는 id 는 store 가 E_FORMAT.
fn set_order(c: &Ctx, order: Vec<String>) -> Overview {
    c.store.set_order(order)?;
    current(c)
}

fn set_auth(c: &Ctx, id: &str, mode: &str) -> Overview {
    check_id(id)?;
    let mode = match mode {
        "account" => AuthMode::Account,
        "apiKey" => AuthMode::ApiKey,
        _ => return Err(format_error("mode", "account")),
    };
    if mode == AuthMode::ApiKey && c.keys.last4(id)?.is_none() {
        return Err(format_error("auth", "account"));
    }
    c.store.set_auth(id, mode)?;
    current(c)
}

fn save_key(c: &Ctx, id: &str, key: &str) -> Overview {
    check_id(id)?;
    if key.len() > MAX_KEY_BYTES {
        return Err(format_error("apiKey", KEY_EXAMPLE));
    }
    c.keys.save(id, key)?;
    current(c)
}

fn delete_key(c: &Ctx, id: &str) -> Overview {
    check_id(id)?;
    c.keys.delete(id)?;
    if c.store.get().auth.get(id) == Some(&AuthMode::ApiKey) {
        c.store.set_auth(id, AuthMode::Account)?;
    }
    current(c)
}

/// 기다리지 않고 지금 캐시로 만든다(첫 확인 전이면 확인 중).
fn current(c: &Ctx) -> Overview {
    build(c, c.cache.snapshot().as_deref())
}

fn build(c: &Ctx, rows: Option<&[StatusRow]>) -> Overview {
    let prefs = c.store.get();
    let mut last4 = Vec::new();
    for p in ai::PROVIDERS.iter() {
        last4.push(c.keys.last4(p.spec().id)?);
    }
    let kinds: BTreeMap<String, AuthKind> = prefs
        .auth
        .iter()
        .map(|(id, m)| (id.clone(), auth_kind(*m)))
        .collect();
    let has_key = ai::PROVIDERS
        .iter()
        .zip(&last4)
        .map(|(p, k)| (p.spec().id.to_owned(), k.is_some()))
        .collect();
    let ov = ai::overview(rows, &prefs.order, &kinds, &has_key);
    let rows_dto = ai::PROVIDERS
        .iter()
        .zip(last4)
        .map(|(p, key_last4)| {
            let s = p.spec();
            let status = rows.and_then(|r| r.iter().find(|r| r.id == s.id));
            let dot = ov.dots.iter().find(|(id, _)| *id == s.id);
            ProviderRowDto {
                id: s.id,
                display_name: s.display_name,
                installed: status.is_some_and(|r| r.installed),
                login: status.map_or("checking", |r| login_str(r.login)),
                plan: status.map_or("unknown", |r| plan_str(r.plan)),
                image_input: s.image_input,
                auth: prefs.auth.get(s.id).copied().unwrap_or_default(),
                key_last4,
                dot: dot.map_or("gray", |(_, d)| dot_str(*d)),
            }
        })
        .collect();
    let (badge, default_provider) = match ov.badge {
        Badge::Checking => ("checking", None),
        Badge::None => ("none", None),
        Badge::Provider(id) => ("provider", Some(id)),
    };
    Ok(AiOverview {
        rows: rows_dto,
        order: prefs.order,
        badge,
        default_provider,
    })
}

fn auth_kind(m: AuthMode) -> AuthKind {
    match m {
        AuthMode::Account => AuthKind::Account,
        AuthMode::ApiKey => AuthKind::ApiKey,
    }
}

fn login_str(l: Login) -> &'static str {
    match l {
        Login::LoggedIn => "loggedIn",
        Login::Expired => "expired",
        Login::LoggedOut => "loggedOut",
        Login::CheckFailed => "checkFailed",
    }
}

fn plan_str(p: Plan) -> &'static str {
    match p {
        Plan::Free => "free",
        Plan::Paid => "paid",
        Plan::Unknown => "unknown",
    }
}

fn dot_str(d: Dot) -> &'static str {
    match d {
        Dot::Green => "green",
        Dot::Yellow => "yellow",
        Dot::Red => "red",
        Dot::Gray => "gray",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    /// 메모리 키 저장소. 형식·끝 4자리는 실제 keys 규칙을 쓴다.
    #[derive(Default)]
    struct FakeKeys {
        map: Mutex<BTreeMap<String, String>>,
        fail_next_save: AtomicBool,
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
            Ok(self.map.lock().unwrap().get(id).map(|k| keys::last4(k)))
        }

        fn delete(&self, id: &str) -> Result<(), AppError> {
            self.map.lock().unwrap().remove(id);
            Ok(())
        }
    }

    /// 테스트마다 다른 데이터 폴더(끝나면 지움). 상태 캐시는 refresh 하지 않는다(실제 CLI 를 띄우지 않음)
    /// → 늘 첫 확인 전.
    struct Fixture {
        dir: PathBuf,
        store: SettingsStore,
        cache: StatusCache,
        keys: FakeKeys,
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
                dir,
            }
        }

        fn ctx(&self) -> Ctx<'_> {
            Ctx {
                store: &self.store,
                cache: &self.cache,
                keys: &self.keys,
            }
        }

        fn file(&self) -> String {
            std::fs::read_to_string(self.dir.join("settings.json")).unwrap_or_default()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            if let Err(e) = std::fs::remove_dir_all(&self.dir) {
                eprintln!("test dir cleanup failed {}: {e}", self.dir.display());
            }
        }
    }

    fn row<'a>(ov: &'a AiOverview, id: &str) -> &'a ProviderRowDto {
        ov.rows.iter().find(|r| r.id == id).expect("row")
    }

    #[test]
    fn t2_6_api_key_mode_without_key_is_rejected() {
        let f = Fixture::new("nokey");
        let err = set_auth(&f.ctx(), "claude", "apiKey").expect_err("rejected");
        assert_eq!(err, format_error("auth", "account"));
        assert_eq!(f.store.get().auth["claude"], AuthMode::Account);
        assert_eq!(f.file(), "", "nothing written");
        let err = set_auth(&f.ctx(), "agy", "apiKey").expect_err("agy has no key");
        assert_eq!(err, format_error("auth", "account"));
    }

    #[test]
    fn t2_6_save_key_keeps_auth_then_api_key_mode_allowed() {
        let f = Fixture::new("savekey");
        let ov = save_key(&f.ctx(), "claude", "sk-cmd-test-9f3a").expect("saved");
        let r = row(&ov, "claude");
        assert_eq!(r.key_last4.as_deref(), Some("9f3a"));
        assert_eq!(r.auth, AuthMode::Account, "save does not switch auth");
        let ov = set_auth(&f.ctx(), "claude", "apiKey").expect("allowed");
        assert_eq!(row(&ov, "claude").auth, AuthMode::ApiKey);
    }

    #[test]
    fn delete_key_in_api_key_mode_reverts_to_account_on_disk() {
        let f = Fixture::new("delete");
        save_key(&f.ctx(), "codex", "sk-cmd-test-d31e").expect("saved");
        set_auth(&f.ctx(), "codex", "apiKey").expect("api key");
        let ov = delete_key(&f.ctx(), "codex").expect("deleted");
        let r = row(&ov, "codex");
        assert_eq!((r.auth, r.key_last4.as_deref()), (AuthMode::Account, None));
        let reloaded = SettingsStore::load(&f.dir).get();
        assert_eq!(reloaded.auth["codex"], AuthMode::Account);
    }

    #[test]
    fn keystore_failure_is_e_keystore_and_auth_kept() {
        let f = Fixture::new("keystore");
        f.keys.fail_next_save.store(true, Ordering::SeqCst);
        let err = save_key(&f.ctx(), "claude", "sk-cmd-test-fa11").expect_err("failed");
        assert_eq!(err, AppError::new(ErrorCode::Keystore, &[]));
        let ov = current(&f.ctx()).expect("overview");
        let r = row(&ov, "claude");
        assert_eq!((r.auth, r.key_last4.as_deref()), (AuthMode::Account, None));
    }

    #[test]
    fn t2_3_sentinel_key_absent_from_dto_and_settings_file() {
        let f = Fixture::new("sentinel");
        let key = "popeditor-dto-test-SENTINEL-7c1d";
        save_key(&f.ctx(), "claude", key).expect("saved");
        let ov = set_auth(&f.ctx(), "claude", "apiKey").expect("api key");
        let wire = serde_json::to_string(&ov).expect("serializes");
        assert!(!wire.contains(key) && !wire.contains("SENTINEL"), "{wire}");
        assert!(wire.contains(r#""keyLast4":"7c1d""#), "{wire}");
        let file = f.file();
        assert!(file.contains("apiKey"), "auth saved: {file}");
        assert!(!file.contains("SENTINEL"), "{file}");
        assert!(!file.contains("7c1d"), "{file}");
    }

    #[test]
    fn before_first_check_badge_and_rows_are_checking() {
        let f = Fixture::new("checking");
        let ov = serde_json::to_value(current(&f.ctx()).expect("overview")).unwrap();
        assert_eq!(ov["badge"], "checking");
        assert_eq!(ov["defaultProvider"], serde_json::Value::Null);
        assert_eq!(ov["order"], serde_json::json!(["claude", "codex", "agy"]));
        let first = serde_json::json!({
            "id": "claude", "displayName": "Claude", "installed": false, "login": "checking",
            "plan": "unknown", "imageInput": true, "auth": "account", "keyLast4": null, "dot": "gray",
        });
        assert_eq!(ov["rows"][0], first);
        let ids: Vec<_> = (0..3).map(|i| ov["rows"][i]["id"].clone()).collect();
        assert_eq!(ids, ["claude", "codex", "agy"]);
    }

    #[test]
    fn inputs_are_checked_at_command_boundary() {
        let f = Fixture::new("inputs");
        let long = "k".repeat(MAX_KEY_BYTES + 1);
        let err = save_key(&f.ctx(), "claude", &long).expect_err("too long");
        assert_eq!(err, format_error("apiKey", KEY_EXAMPLE));
        let err = set_auth(&f.ctx(), "claude", "token").expect_err("bad mode");
        assert_eq!(err, format_error("mode", "account"));
        let unknown = format_error("id", "claude");
        let err = save_key(&f.ctx(), "gemini", "k-1234").expect_err("unknown id");
        assert_eq!(err, unknown);
        assert_eq!(delete_key(&f.ctx(), "x").expect_err("unknown id"), unknown);
        let order = vec!["claude".to_owned(); 17];
        let err = format_error("order", r#"["claude","codex","agy"]"#);
        assert_eq!(set_order(&f.ctx(), order).expect_err("long"), err);
    }
}
