// settings 명령: `settings_*` 7개와 화면 DTO `AiOverview`(spec F2). 명령 본체는 Tauri 없이 부를 수 있는 내부 함수.
// 키 원문은 DTO 타입에 칸이 없다(DTO 는 dto.rs, 끝 4자리만). 로그에는 키를 넣지 않는다.
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use log::Level;
use tauri::{AppHandle, Manager};

use self::dto::{auth_kind, dot_str, login_str, plan_str, AiOverview, ProviderRowDto};
use super::{check_id, format_error, AuthMode, SettingsStore};
use crate::ai::keys::{self, KeyState};
use crate::ai::{self, AuthKind, Badge, StatusCache, StatusRow};
use crate::error::{AppError, ErrorCode};

/// 명령 경계 사전 검사: 키 바이트 상한(글자 수·공백 규칙은 `keys::validate`).
const MAX_KEY_BYTES: usize = 4096;
/// keys 의 E_FORMAT 예시와 같은 문구(원문 없이 고정).
const KEY_EXAMPLE: &str = "1~512자, 공백 없이";

/// 키 저장소 경계. 실제는 `ai::keys`, 테스트는 메모리 대역(ai::keys 테스트와 같은 저장소 target 을 다투지 않게).
trait KeyStore {
    fn save(&self, id: &str, key: &str) -> Result<(), AppError>;
    fn last4(&self, id: &str) -> Result<Option<String>, AppError>;
    fn delete(&self, id: &str) -> Result<(), AppError>;
    /// 아래 기본 구현은 잠김이 없는 저장소용(메모리 대역).
    fn status(&self, id: &str) -> Result<KeyState, AppError> {
        let key = self.last4(id)?;
        Ok(key.map_or(KeyState::Missing, |_| KeyState::Readable))
    }
    fn any_locked(&self) -> bool {
        false
    }
    fn unlock(&self) -> Result<(), AppError> {
        Ok(())
    }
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

    fn status(&self, id: &str) -> Result<KeyState, AppError> {
        keys::status(id)
    }

    fn any_locked(&self) -> bool {
        keys::any_locked()
    }

    fn unlock(&self) -> Result<(), AppError> {
        keys::unlock()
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

    /// 시작 때 잠금 해제 창이 떠 있으면 닫힐 때까지 기다린 뒤 확인한다(그동안 배지 확인 중).
    fn refresh(&self) -> Vec<StatusRow> {
        keys::start_once();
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

/// 잠금 풀기(사용자가 누를 때만). 거절·30초 초과는 잠김 그대로인 화면 값, 그 밖의 실패는 E_KEYSTORE.
#[tauri::command]
pub(crate) async fn settings_unlock_keys(app: AppHandle) -> Overview {
    blocking(app, "unlock_keys", Level::Info, String::new(), unlock_keys).await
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
        let cmd = format!("settings_{op}");
        let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
        Err(AppError::new(ErrorCode::Ipc, &[("cmd", &cmd)])
            .with_cause(format!("task join failed panic={panic}")))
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

/// 종단: 성공은 명령 레벨, 실패는 오류의 의미 레벨(입력 거부 INFO · 사람 조치 ERROR)로 원인과 함께 한 줄(D6-1).
fn finish(op: &str, level: Level, ctx: String, started: Instant, result: Overview) -> Overview {
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(o) => {
            log::log!(target: "settings", level, "{op} result=ok {ctx} badge={} ms={ms}", o.badge)
        }
        Err(e) => {
            let lv = e.level();
            log::log!(target: "settings", lv, "{op} result=rejected {ctx} {} ms={ms}", e.for_log())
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

/// 저장한 키가 잠겨 있으면 거부한다. 저장한 키가 없으면 저장소가 잠겨 있어도 통과(저장이 창을 띄움).
fn save_key(c: &Ctx, id: &str, key: &str) -> Overview {
    check_id(id)?;
    if key.len() > MAX_KEY_BYTES {
        return Err(format_error("apiKey", KEY_EXAMPLE));
    }
    let _serial = serial();
    reject_locked(c)?;
    c.keys.save(id, key)?;
    current(c)
}

/// 인증 방식 되돌리기(쓰기 실패 E_SAVE, 키 그대로)를 먼저, 그다음 키 삭제(실패 E_KEYSTORE, 키 남음+계정 로그인).
/// 저장한 키가 잠겨 있으면 인증 방식도 건드리지 않고 거부한다.
fn delete_key(c: &Ctx, id: &str) -> Overview {
    check_id(id)?;
    let _serial = serial();
    reject_locked(c)?;
    if c.store.get().auth.get(id) == Some(&AuthMode::ApiKey) {
        c.store.set_auth(id, AuthMode::Account)?;
    }
    c.keys.delete(id)?;
    current(c)
}

/// 잠긴 동안 키 저장·삭제는 창을 띄우지 않고 E_KEYSTORE(spec F2).
fn reject_locked(c: &Ctx) -> Result<(), AppError> {
    if c.keys.any_locked() {
        return Err(AppError::new(ErrorCode::Keystore, &[]).with_cause("stored keys are locked"));
    }
    Ok(())
}

/// 키·인증 방식을 바꾸지 않아 `KEY_AUTH` 락을 잡지 않는다(창을 기다리는 30초 동안 다른 명령이 막히지 않게).
fn unlock_keys(c: &Ctx) -> Overview {
    c.keys.unlock()?;
    current(c)
}

/// 기다리지 않고 지금 캐시로 만든다(첫 확인 전이면 확인 중).
fn current(c: &Ctx) -> Overview {
    build(c, c.cache.snapshot().as_deref())
}

/// 키 상태와 끝 4자리(읽을 수 있을 때만 읽음). 상태 조회·읽기 실패는 그 행만 키 없음으로 보인다
/// (오류를 반환하지 않는 복구 경로라 여기서 WARN + 원인).
fn shown_key(c: &Ctx, id: &str) -> (KeyState, Option<String>) {
    let read = c.keys.status(id).and_then(|state| match state {
        KeyState::Readable => Ok((state, c.keys.last4(id)?)),
        KeyState::Missing | KeyState::Locked => Ok((state, None)),
    });
    read.unwrap_or_else(|e| {
        log::warn!(target: "settings", "overview key unreadable, row shown without key provider={id} {}", e.for_log());
        (KeyState::Missing, None)
    })
}

fn build(c: &Ctx, rows: Option<&[StatusRow]>) -> Overview {
    let prefs = c.store.get();
    let shown = ai::PROVIDERS.map(|p| shown_key(c, p.spec().id));
    let kinds: BTreeMap<String, AuthKind> = prefs
        .auth
        .iter()
        .map(|(id, m)| (id.clone(), auth_kind(*m)))
        .collect();
    let states = ai::PROVIDERS
        .iter()
        .zip(&shown)
        .map(|(p, (state, _))| (p.spec().id.to_owned(), *state))
        .collect();
    let ov = ai::overview(rows, &prefs.order, &kinds, &states);
    let rows_dto = ai::PROVIDERS
        .iter()
        .zip(shown)
        .map(|(p, (key, key_last4))| {
            let s = p.spec();
            let status = rows.and_then(|r| r.iter().find(|r| r.id == s.id));
            let usable = status.map(|r| ai::usable(r, kinds.get(s.id).copied(), Some(key)));
            let dot = ov.dots.iter().find(|(id, _)| *id == s.id);
            ProviderRowDto {
                id: s.id,
                display_name: s.display_name,
                installed: status.is_some_and(|r| r.installed),
                login: status.map_or("checking", |r| login_str(r.login)),
                plan: status.map_or("unknown", |r| plan_str(r.plan)),
                image_input: s.image_input,
                auth: prefs.auth.get(s.id).copied().unwrap_or_default(),
                key_supported: s.key_env.is_some(),
                key_last4,
                key_locked: key == KeyState::Locked,
                unusable_reason: usable.and_then(Result::err).map(|why| why.code()),
                dot: dot.map_or("gray", |(_, d)| dot_str(*d)),
                choice: dto::choice_dto(s.id, &prefs),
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

#[path = "dto.rs"]
mod dto;
#[path = "model_commands.rs"]
pub(super) mod model_commands;

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
