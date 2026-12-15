// settings 명령: `settings_*` 6개와 화면 DTO `AiOverview`(spec F2). 명령 본체는 Tauri 없이 부를 수 있는 내부 함수.
// 키 원문은 DTO 타입에 칸이 없다(DTO 는 dto.rs, 끝 4자리만). 로그에는 키를 넣지 않는다.
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use log::Level;
use tauri::{AppHandle, Manager};

use self::boundary::{KeyStore, OsKeys, Status};
use self::conn_commands::Shown;
use self::dto::{dot_str, login_str, plan_str, AiOverview, ProviderRowDto};
use self::login_session::Logins;
use super::{format_error, SettingsStore};
use crate::ai::conn::CONNS;
use crate::ai::keys::KeyState;
use crate::ai::usage::UsageCache;
use crate::ai::{self, StatusCache, StatusRow};
use crate::error::{AppError, ErrorCode};

/// 명령 경계 사전 검사: 키 바이트 상한(글자 수·공백 규칙은 `keys::validate`).
const MAX_KEY_BYTES: usize = 4096;
/// keys 의 E_FORMAT 예시와 같은 문구(원문 없이 고정).
const KEY_EXAMPLE: &str = "1~512자, 공백 없이";

/// 명령 한 번이 쓰는 상태.
struct Ctx<'a> {
    store: &'a SettingsStore,
    cache: &'a dyn Status,
    keys: &'a dyn KeyStore,
    logins: &'a Logins,
    usage: &'a UsageCache,
}

type Overview = Result<AiOverview, AppError>;

/// 키를 바꾸는 명령(save_key·delete_key)의 검사~저장을 한 구간으로 직렬화한다.
static KEY_WRITE: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    KEY_WRITE.lock().unwrap_or_else(PoisonError::into_inner)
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

/// 키 저장. 저장 실패 E_KEYSTORE.
#[tauri::command]
pub(crate) async fn settings_save_key(app: AppHandle, id: String, key: String) -> Overview {
    let ctx = format!("provider={:?}", short(&id));
    blocking(app, "save_key", Level::Info, ctx, move |c| {
        save_key(c, &id, &key)
    })
    .await
}

/// 키 삭제. 삭제 실패 E_KEYSTORE.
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
        let (logins, usage) = (app.state::<Logins>(), app.state::<UsageCache>());
        f(&os_ctx(&store, &cache, &logins, &usage))
    })
    .await
    .unwrap_or_else(|e| Err(join_error(op, &e)));
    finish(op, level, ctx, started, result)
}

fn join_error(op: &str, e: &tauri::Error) -> AppError {
    let panic = matches!(e, tauri::Error::JoinError(j) if j.is_panic());
    ipc_error(op).with_cause(format!("task join failed panic={panic}"))
}

fn ipc_error(op: &str) -> AppError {
    AppError::new(ErrorCode::Ipc, &[("cmd", &format!("settings_{op}"))])
}

fn os_ctx<'a>(
    store: &'a SettingsStore,
    cache: &'a StatusCache,
    logins: &'a Logins,
    usage: &'a UsageCache,
) -> Ctx<'a> {
    Ctx {
        store,
        cache,
        keys: &OsKeys,
        logins,
        usage,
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

fn set_order(c: &Ctx, order: Vec<String>) -> Overview {
    conn_commands::check_order(&order)?;
    c.store.set_order(order)?;
    current(c)
}

/// 저장한 키가 잠겨 있으면 거부한다. 저장한 키가 없으면 저장소가 잠겨 있어도 통과(저장이 창을 띄움).
fn save_key(c: &Ctx, id: &str, key: &str) -> Overview {
    conn_commands::check_key_id(id)?;
    if key.len() > MAX_KEY_BYTES {
        return Err(format_error("apiKey", KEY_EXAMPLE));
    }
    let _serial = serial();
    reject_locked(c)?;
    c.keys.save(id, key)?;
    current(c)
}

/// 저장한 키가 잠겨 있으면 거부한다.
fn delete_key(c: &Ctx, id: &str) -> Overview {
    conn_commands::check_key_id(id)?;
    let _serial = serial();
    reject_locked(c)?;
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

/// 키를 바꾸지 않아 `KEY_WRITE` 락을 잡지 않는다(창을 기다리는 30초 동안 다른 명령이 막히지 않게).
/// 풀렸으면 키 잠김으로 쉬던 OpenRouter 사용량을 버려 다음 조회가 바로 돈다(spec F13). 거절이면 그대로.
fn unlock_keys(c: &Ctx) -> Overview {
    c.keys.unlock()?;
    if !c.keys.any_locked() {
        c.usage.invalidate("openrouter");
    }
    current(c)
}

/// 기다리지 않고 지금 캐시로 만든다(첫 확인 전이면 확인 중).
fn current(c: &Ctx) -> Overview {
    build(c, c.cache.snapshot().as_deref())
}

/// 키 상태와 끝 4자리(`last4` 이고 읽을 수 있을 때만 읽음). 상태 조회·읽기 실패는 그 행만 키 없음으로 보인다
/// (오류를 반환하지 않는 복구 경로라 여기서 WARN + 원인).
fn shown_key(c: &Ctx, id: &str, last4: bool) -> (KeyState, Option<String>) {
    let read = c.keys.status(id).and_then(|state| match state {
        KeyState::Readable if last4 => Ok((state, c.keys.last4(id)?)),
        _ => Ok((state, None)),
    });
    read.unwrap_or_else(|e| {
        log::warn!(target: "settings", "overview key unreadable, row shown without key provider={id} {}", e.for_log());
        (KeyState::Missing, None)
    })
}

/// 옛 행의 키는 같은 키링 항목을 쓰는 연결에서 가져온다(claude=anthropic, codex=openai). 그런 연결이 없으면(agy) None.
fn old_key(keyed: &Shown, id: &str) -> Option<(KeyState, Option<String>)> {
    let t = format!("popeditor:{id}");
    let k = CONNS.iter().find(|k| k.key_target == Some(&*t))?;
    keyed.get(k.id).cloned()
}

fn build(c: &Ctx, rows: Option<&[StatusRow]>) -> Overview {
    let prefs = c.store.get();
    let keyed = conn_commands::shown_keys(c);
    let shown = ai::PROVIDERS.map(|p| old_key(&keyed, p.spec().id));
    let ov = ai::overview(rows, &prefs.order);
    let rows_dto = ai::PROVIDERS
        .iter()
        .zip(shown)
        .map(|(p, k)| {
            let s = p.spec();
            let key_supported = k.is_some();
            let (key, key_last4) = k.unwrap_or((KeyState::Missing, None));
            let status = rows.and_then(|r| r.iter().find(|r| r.id == s.id));
            let usable = status.map(ai::usable);
            let dot = ov.dots.iter().find(|(id, _)| *id == s.id);
            ProviderRowDto {
                id: s.id,
                display_name: s.display_name,
                installed: status.is_some_and(|r| r.installed),
                login: status.map_or("checking", |r| login_str(r.login)),
                plan: status.map_or("unknown", |r| plan_str(r.plan)),
                image_input: s.image_input,
                key_supported,
                key_last4,
                key_locked: key == KeyState::Locked,
                unusable_reason: usable.and_then(Result::err).map(|why| why.code()),
                dot: dot.map_or("gray", |(_, d)| dot_str(*d)),
                choice: dto::choice_dto(s.id, &prefs),
            }
        })
        .collect();
    let (badge, default_provider) = dto::old_badge(ov.badge);
    Ok(AiOverview {
        board: conn_commands::board_dto(&prefs, rows, &keyed, c.logins.logging_in()),
        rows: rows_dto,
        order: prefs.order,
        usage: prefs.usage.clone(),
        general: prefs.general,
        badge,
        default_provider,
        models_failed: model_commands::models_failed(),
    })
}

#[path = "boundary.rs"]
mod boundary;
#[path = "conn_commands.rs"]
pub(super) mod conn_commands;
#[path = "dto.rs"]
mod dto;
#[path = "general_commands.rs"]
pub(super) mod general_commands;
#[path = "login_commands.rs"]
pub(super) mod login_commands;
#[path = "login_session.rs"]
pub(super) mod login_session;
#[path = "login_slot.rs"]
mod login_slot;
#[path = "model_commands.rs"]
pub(super) mod model_commands;
#[path = "usage_commands.rs"]
pub(super) mod usage_commands;
#[path = "usage_prefs.rs"]
pub(super) mod usage_prefs;

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
