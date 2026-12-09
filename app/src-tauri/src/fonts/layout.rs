// fonts::layout: 명령 `fonts_layout` — 화면이 보낸 텍스트 묶음을 render::layout 으로 줄바꿈한다(render.md R1·R5,
// 명세 F8·F9 T9.8). 편집기와 출력이 같은 함수로 줄을 나눈다. 폰트는 FontStore(내장 + 업로드), 없는 폰트는 render 의 대체 순서.
use std::time::Instant;

use popeditor_render::{layout, FontSet, LayoutError, TextInput, TextLayout};
use tauri::{AppHandle, Manager};

use super::cache::FontBytes;
use super::{builtin, FontStore};
use crate::error::{AppError, ErrorCode};

/// render.md R4: 한 호출이 이보다 오래 걸릴 때만 성공 로그(Debug).
const SLOW_MS: u128 = 16;

/// 텍스트 요소 묶음 → 같은 순서의 레이아웃. 하나라도 거부되면 전체 오류.
/// shortcut: IPC 가 JSON 을 다 받아 역직렬화한 뒤의 개수·길이 검사라 메모리 사용은 못 막음, 본문 크기 상한이 생기면 그 앞단으로.
#[tauri::command]
pub(crate) async fn fonts_layout(
    app: AppHandle,
    texts: Vec<TextInput>,
) -> Result<Vec<TextLayout>, AppError> {
    let started = Instant::now();
    let n = texts.len();
    let result =
        tauri::async_runtime::spawn_blocking(move || layout_all(&app.state::<FontStore>(), &texts))
            .await
            .unwrap_or_else(|e| {
                let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
                Err(AppError::new(ErrorCode::Ipc, &[("cmd", "fonts_layout")])
                    .with_cause(format!("task join failed panic={panic}")))
            });
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(_) if ms > SLOW_MS => log::debug!(target: "fonts", "layout result=ok texts={n} ms={ms}"),
        Ok(_) => {}
        Err(e) => {
            log::log!(target: "fonts", e.level(), "layout result=rejected texts={n} {} ms={ms}", e.for_log())
        }
    }
    result
}

/// 입력 검사 → 폰트 바이트 모으기(락은 FontStore 안에서만) → 요소마다 render::layout.
fn layout_all(store: &FontStore, texts: &[TextInput]) -> Result<Vec<TextLayout>, AppError> {
    check(texts)?;
    let fonts = font_bytes(store, texts);
    let mut set = FontSet::default();
    for (family, weight, data) in &fonts {
        set.insert(family, *weight, data);
    }
    texts
        .iter()
        .map(|t| layout(t, &set).map_err(layout_error))
        .collect()
}

/// 개수 > elementsMax = E_TOO_MANY, 글자 수 > textMaxChars·글자 크기·상자 폭이 limits 밖 = E_RANGE.
fn check(texts: &[TextInput]) -> Result<(), AppError> {
    let l = popeditor_core::limits::get();
    if texts.len() > l.elements_max {
        let n = l.elements_max.to_string();
        return Err(AppError::new(
            ErrorCode::TooMany,
            &[("field", "texts"), ("n", &n)],
        ));
    }
    let size = (l.text_size_min_px, l.text_size_max_px);
    let width = (l.element_size_min_px, l.element_size_max_px);
    let within = |v: f32, (min, max): (u32, u32)| (min as f32..=max as f32).contains(&v);
    for t in texts {
        if t.content.chars().count() > l.text_max_chars {
            let max = l.text_max_chars.to_string();
            let params = [("field", "content"), ("min", "0"), ("max", &max)];
            return Err(AppError::new(ErrorCode::Range, &params));
        }
        if !within(t.size, size) {
            return Err(range("size", size));
        }
        if !within(t.width, width) {
            return Err(range("width", width));
        }
    }
    Ok(())
}

fn range(field: &str, (min, max): (u32, u32)) -> AppError {
    let (min, max) = (min.to_string(), max.to_string());
    AppError::new(
        ErrorCode::Range,
        &[("field", field), ("min", &min), ("max", &max)],
    )
}

/// 내장 전부(대체 순서용) + 요청 패밀리의 업로드 굵기 전부(가장 가까운 굵기용). 파일이 없는 업로드분은 빠져 대체된다.
fn font_bytes(store: &FontStore, texts: &[TextInput]) -> Vec<(String, u16, FontBytes)> {
    let builtin = builtin::fonts()
        .iter()
        .map(|f| (f.family.clone(), f.weight));
    let uploads = store
        .entries()
        .into_iter()
        .filter(|e| texts.iter().any(|t| t.family == e.family))
        .map(|e| (e.family, e.weight));
    builtin
        .chain(uploads)
        .filter_map(|(family, weight)| {
            let data = store.bytes(&family, weight)?;
            Some((family, weight, data))
        })
        .collect()
}

/// 번역 자리: 로그 없이 원인을 싣는다. size·width 는 check 가 걸러 InvalidInput 은 lineHeight(양수·유한수 아님).
/// 폰트 오류는 자기 저장 파일(내장·검증된 업로드)의 손상이라 사람 조치(fault).
fn layout_error(e: LayoutError) -> AppError {
    let err = match &e {
        LayoutError::InvalidInput => {
            let params = [("field", "lineHeight"), ("example", "1.25")];
            AppError::new(ErrorCode::Format, &params)
        }
        LayoutError::NoFont(k) | LayoutError::BrokenFont(k) => {
            AppError::new(ErrorCode::FileBroken, &[("file", &k.family)]).fault()
        }
    };
    err.with_cause(format_args!("layout err={e}"))
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
