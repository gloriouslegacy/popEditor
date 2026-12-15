// settings 모델 명령 `settings_set_model`(spec F2 제공자별 모델·추론 강도). commands.rs 가 꽉 차 하위 모듈(`#[path]`)로
// 따로 두고, 같은 Ctx·블로킹 실행·종단 `finish` 를 쓴다. 조회 실패 연결 집합(`modelsFailed`)도 여기 둔다.
use std::collections::BTreeSet;

use log::Level;
use tauri::AppHandle;

use super::{blocking, current, short, Ctx, Overview};
use crate::ai::conn::CONNS;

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

/// 이번 세션에 모델 목록 조회가 실패한 연결(파일에 남기지 않음, 재시작하면 빈 집합).
#[cfg(not(test))]
fn with_failed<R>(f: impl FnOnce(&mut BTreeSet<String>) -> R) -> R {
    use std::sync::{Mutex, PoisonError};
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
#[cfg_attr(not(test), expect(dead_code, reason = "P14d2 조회 명령에서 씀"))]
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
