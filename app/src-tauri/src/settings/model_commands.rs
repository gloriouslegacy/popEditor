// settings 모델 명령 `settings_set_model`(spec F2 제공자별 모델·추론 강도)·`settings_refresh_models`(F12 모델 목록 줄).
// commands.rs 가 꽉 차 하위 모듈(`#[path]`)로 따로 두고, 같은 Ctx·블로킹 실행·종단 `finish` 를 쓴다.
// 조회 실패 연결 집합(`modelsFailed`)도 여기 둔다.
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::Instant;

use log::Level;
use tauri::{AppHandle, Manager};

use super::{blocking, current, finish, format_error, join_error, os_ctx, short, Ctx, Overview};
use super::{Logins, SettingsStore, StatusCache, UsageCache};
use crate::ai::conn::{Transport, CONNS};
use crate::ai::fetched::{self, RefreshFail};
use crate::settings::model_cache;

const REFRESH_OP: &str = "refresh_models";

/// 같은 연결의 목록 조회는 한 번에 하나(연결 표 위치마다 락 하나, 다른 연결끼리는 막지 않음).
/// 겹친 호출은 기다리지 않고 요청 0회로 현재 개요를 돌려준다(연타가 외부 요청으로 쌓이지 않게).
static REFRESH: [Mutex<()>; CONNS.len()] = [const { Mutex::new(()) }; CONNS.len()];

/// model null = CLI 기본값, effort null = 지정 안 함(강도를 지원하지 않는 CLI 만).
/// 목록 밖 모델·그 CLI 가 지원하지 않는 강도는 E_FORMAT(저장 안 함), 쓰기 실패 E_SAVE.
#[tauri::command]
pub(crate) async fn settings_set_model(
    app: AppHandle,
    provider: String,
    model: Option<String>,
    effort: Option<String>,
) -> Overview {
    let (m, e) = (model.as_deref().map(short), effort.as_deref().map(short));
    let ctx = format!("provider={:?} model={m:?} effort={e:?}", short(&provider));
    blocking(app, "set_model", Level::Info, ctx, move |c| {
        set_model(c, &provider, model.as_deref(), effort.as_deref())
    })
    .await
}

pub(super) fn set_model(
    c: &Ctx,
    provider: &str,
    model: Option<&str>,
    effort: Option<&str>,
) -> Overview {
    c.store.set_model(provider, model, effort)?;
    current(c)
}

/// 모델 목록을 조회해 등록부·마지막 조회값 파일·조회 실패 표시에 반영한다(조회 시점은 화면이 정함, connect.md V-9).
/// 등록부가 없는 연결 = E_FORMAT(조회 없음). 키 없음·잠김·지원 안 함은 요청 0회라 실패로 표시하지 않는다.
/// CLI 연결(agy)의 읽기 실패도 오류가 아니라 표시하지 않는다(spec F2 2026-12-16).
#[tauri::command]
pub(crate) async fn settings_refresh_models(app: AppHandle, provider: String) -> Overview {
    let (started, ctx) = (Instant::now(), format!("provider={:?}", short(&provider)));
    let done = tauri::async_runtime::spawn_blocking(move || {
        let (store, cache) = (app.state::<SettingsStore>(), app.state::<StatusCache>());
        let (logins, usage) = (app.state::<Logins>(), app.state::<UsageCache>());
        let c = os_ctx(&store, &cache, &logins, &usage);
        // 앱 종료 때 이 조회를 끊는 경로가 없어 취소는 조회 마감(10초)에 맡긴다.
        refresh_models(&c, &provider, |id| {
            fetched::refresh(id, &AtomicBool::new(false))
        })
    })
    .await;
    let (outcome, result) =
        done.unwrap_or_else(|e| (String::new(), Err(join_error(REFRESH_OP, &e))));
    let ctx = format!("{ctx} {outcome}");
    finish(REFRESH_OP, Level::Info, ctx, started, result)
}

/// 반환 앞쪽은 종단 로그에 붙일 결과 종류·등록부 개수(키·ID 원문 없음).
pub(super) fn refresh_models(
    c: &Ctx,
    provider: &str,
    refresh: impl FnOnce(&str) -> Result<usize, RefreshFail>,
) -> (String, Overview) {
    let listed = CONNS
        .iter()
        .position(|k| k.id == provider && fetched::listed(k.id));
    let Some(i) = listed else {
        return (String::new(), Err(format_error("provider", "anthropic")));
    };
    let id = CONNS[i].id;
    let serial = match REFRESH[i].try_lock() {
        Ok(g) => Some(g),
        Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    };
    let kind = match serial {
        None => "busy".to_owned(),
        Some(_serial) => {
            let result = refresh(id);
            match result {
                Ok(_) => {
                    mark(id, false);
                    model_cache::save(&c.store.dir, id);
                }
                Err(RefreshFail::Unsupported | RefreshFail::NoKey | RefreshFail::Locked) => {}
                Err(_) => mark(id, CONNS[i].transport == Transport::Http),
            }
            result.map_or_else(|k| format!("{k:?}"), |_| "ok".to_owned())
        }
    };
    let outcome = format!("refresh={kind} ids={}", fetched::ids(id).len());
    (outcome, current(c))
}

/// 이번 세션에 모델 목록 조회가 실패한 연결(파일에 남기지 않음, 재시작하면 빈 집합).
#[cfg(not(test))]
fn with_failed<R>(f: impl FnOnce(&mut BTreeSet<String>) -> R) -> R {
    static FAILED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    f(&mut FAILED.lock().unwrap_or_else(PoisonError::into_inner))
}

/// 테스트는 스레드마다 집합을 따로 둔다(병렬 테스트끼리 간섭하지 않게).
#[cfg(test)]
fn with_failed<R>(f: impl FnOnce(&mut BTreeSet<String>) -> R) -> R {
    use std::cell::RefCell;
    thread_local! {
        static FAILED: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
    }
    FAILED.with_borrow_mut(f)
}

/// 조회 결과를 적는다: 실패면 넣고 성공이면 뺀다.
pub(super) fn mark(id: &str, failed: bool) {
    with_failed(|s| {
        if failed {
            s.insert(id.to_owned());
        } else {
            s.remove(id);
        }
    });
}

/// 조회 실패 연결 id(연결 표 순서).
pub(super) fn models_failed() -> Vec<&'static str> {
    with_failed(|s| {
        (CONNS.iter())
            .filter(|c| s.contains(c.id))
            .map(|c| c.id)
            .collect()
    })
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
