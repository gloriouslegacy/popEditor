// settings 모델 명령 `settings_set_model`(spec F2 제공자별 모델·추론 강도). commands.rs 가 꽉 차 하위 모듈(`#[path]`)로
// 따로 두고, 같은 Ctx·블로킹 실행·종단 `finish` 를 쓴다.
use log::Level;
use tauri::AppHandle;

use super::{blocking, current, short, Ctx, Overview};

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
