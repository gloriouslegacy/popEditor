// settings 명령: `settings_*` 6개와 화면 DTO `AiOverview`(spec F2). 명령 본체는 Tauri 없이 부를 수 있는 내부 함수.
// 키 원문은 DTO 타입에 칸이 없다(끝 4자리만, 확인 때 저장소에서 계산). 로그에는 키를 넣지 않는다.
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use log::Level;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::{check_id, format_error, AuthMode, SettingsStore};
use crate::ai::{self, keys, AuthKind, Badge, Dot, Login, Plan, StatusCache, StatusRow};
use crate::error::{AppError, ErrorCode};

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

/// 상태 확인 경계. 실제는 `StatusCache`(CLI 실행), 테스트는 대역(CLI 를 띄우지 않게).
trait Status {
    fn snapshot(&self) -> Option<Vec<StatusRow>>;
    fn refresh(&self) -> Vec<StatusRow>;
}

impl Status for StatusCache {
    fn snapshot(&self) -> Option<Vec<StatusRow>> {
        StatusCache::snapshot(self)
    }

    fn refresh(&self) -> Vec<StatusRow> {
        StatusCache::refresh(self)
    }
}

/// 명령 한 번이 쓰는 상태.
struct Ctx<'a> {
    store: &'a SettingsStore,
    cache: &'a dyn Status,
    keys: &'a dyn KeyStore,
}

type Overview = Result<AiOverview, AppError>;

/// 키·인증을 바꾸는 명령(set_auth·save_key·delete_key)의 검사~저장을 한 구간으로 직렬화한다.
static KEY_AUTH: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    KEY_AUTH.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 설정 창 열기. 첫 확인이 진행 중이면 끝날 때까지 기다린다.
#[tauri::command]
pub(crate) async fn settings_get(app: AppHandle) -> Overview {
    blocking(app, "get", Level::Debug, String::new(), get).await
}

/// 다시 확인(마지막 확인 뒤 3초 안이면 캐시, StatusCache 가 처리).
#[tauri::command]
pub(crate) async fn settings_recheck(app: AppHandle) -> Overview {
    blocking(app, "recheck", Level::Debug, String::new(), recheck).await
}

#[tauri::command]
pub(crate) async fn settings_set_order(app: AppHandle, order: Vec<String>) -> Overview {
    let ctx = format!("count={}", order.len());
    blocking(app, "set_order", Level::Info, ctx, move |c| {
        set_order(c, order)
    })
    .await
}

/// mode `account`|`apiKey`. 키가 없으면 API 키 방식 거부(E_FORMAT field=`auth`).
#[tauri::command]
pub(crate) async fn settings_set_auth(app: AppHandle, id: String, mode: String) -> Overview {
    let ctx = format!("provider={:?} mode={:?}", short(&id), short(&mode));
    blocking(app, "set_auth", Level::Info, ctx, move |c| {
        set_auth(c, &id, &mode)
    })
    .await
}

/// 키 저장. 성공해도 인증 방식은 바꾸지 않는다. 저장 실패 E_KEYSTORE.
#[tauri::command]
pub(crate) async fn settings_save_key(app: AppHandle, id: String, key: String) -> Overview {
    let ctx = format!("provider={:?}", short(&id));
    blocking(app, "save_key", Level::Info, ctx, move |c| {
        save_key(c, &id, &key)
    })
    .await
}

/// 키 삭제. 그 제공자가 API 키 방식이었으면 먼저 계정 로그인으로 되돌려 저장(쓰기 실패 E_SAVE, 키 유지).
#[tauri::command]
pub(crate) async fn settings_delete_key(app: AppHandle, id: String) -> Overview {
    let ctx = format!("provider={:?}", short(&id));
    blocking(app, "delete_key", Level::Info, ctx, move |c| {
        delete_key(c, &id)
    })
    .await
}

/// 블로킹 스레드에서 상태를 꺼내 실행한다(확인 대기·파일·자격 증명 I/O 가 async 런타임을 막지 않게).
async fn blocking<F>(app: AppHandle, op: &'static str, level: Level, ctx: String, f: F) -> Overview
where
    F: FnOnce(&Ctx) -> Overview + Send + 'static,
{
    let started = Instant::now();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let (store, cache) = (app.state::<SettingsStore>(), app.state::<StatusCache>());
        f(&os_ctx(&store, &cache))
    })
    .await
    .unwrap_or_else(|e| {
        log::error!(target: "settings", "{op} task failed err={e}");
        let cmd = format!("settings_{op}");
        Err(AppError::new(ErrorCode::Ipc, &[("cmd", &cmd)]))
    });
    finish(op, level, ctx, started, result)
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

/// 키 읽기 실패면 API 키 방식을 허용하지 않고 E_KEYSTORE.
fn set_auth(c: &Ctx, id: &str, mode: &str) -> Overview {
    check_id(id)?;
    let mode = match mode {
        "account" => AuthMode::Account,
        "apiKey" => AuthMode::ApiKey,
        _ => return Err(format_error("mode", "account")),
    };
    let _serial = serial();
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
    let _serial = serial();
    c.keys.save(id, key)?;
    current(c)
}

/// 인증 방식 되돌리기(쓰기 실패 E_SAVE, 키 그대로)를 먼저, 그다음 키 삭제(실패 E_KEYSTORE, 키 남음+계정 로그인).
fn delete_key(c: &Ctx, id: &str) -> Overview {
    check_id(id)?;
    let _serial = serial();
    if c.store.get().auth.get(id) == Some(&AuthMode::ApiKey) {
        c.store.set_auth(id, AuthMode::Account)?;
    }
    c.keys.delete(id)?;
    current(c)
}

/// 기다리지 않고 지금 캐시로 만든다(첫 확인 전이면 확인 중).
fn current(c: &Ctx) -> Overview {
    build(c, c.cache.snapshot().as_deref())
}

/// 키 읽기 실패는 그 행만 키 없음으로 보인다(원인 WARN 은 keys::load 가 남김).
fn shown_last4(c: &Ctx, id: &str) -> Option<String> {
    c.keys.last4(id).unwrap_or_else(|_| {
        log::warn!(target: "settings", "overview key unreadable, row shown without key provider={id}");
        None
    })
}

fn build(c: &Ctx, rows: Option<&[StatusRow]>) -> Overview {
    let prefs = c.store.get();
    let last4: Vec<_> = ai::PROVIDERS
        .iter()
        .map(|p| shown_last4(c, p.spec().id))
        .collect();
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
#[path = "commands_tests.rs"]
mod tests;
