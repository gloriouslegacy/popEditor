// fonts::layout: 명령 `fonts_layout` — 화면이 보낸 텍스트 묶음을 render::layout 으로 줄바꿈한다(render.md R1·R5,
// 명세 F8·F9 T9.8). 편집기와 출력이 같은 함수로 줄을 나눈다. 폰트는 FontStore(내장 + 업로드), 없는 폰트는 render 의 대체 순서.
use std::time::Instant;

use popeditor_core::{Design, ElementKind, TextProps};
use popeditor_render::{
    font_info, layout, Align, Embedding, FontKey, FontSet, LayoutError, TextInput, TextLayout,
};
use tauri::{AppHandle, Manager};

use super::cache::FontBytes;
use super::{builtin, FontStore};
use crate::error::{AppError, ErrorCode};

/// render.md R4: 한 호출이 이보다 오래 걸릴 때만 성공 로그(Debug).
const SLOW_MS: u128 = 16;

/// 레이아웃에 넣은 폰트(패밀리, 굵기, 바이트).
type Fonts = Vec<(String, u16, FontBytes)>;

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

/// 출력(F9)이 쓰는 묶음: 레이아웃은 `design.elements` 와 같은 순서(텍스트 아닌 요소는 None), `fonts` 는 런이 쓴 폰트(중복 없음).
#[derive(Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "export 출력(F9)이 읽는다"))]
pub(crate) struct LayoutBundle {
    pub(crate) layouts: Vec<Option<TextLayout>>,
    pub(crate) fonts: Vec<UsedFont>,
}

#[derive(Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "export 출력(F9)이 읽는다"))]
pub(crate) struct UsedFont {
    pub(crate) key: FontKey,
    pub(crate) bytes: FontBytes,
    /// fsType 이 포함을 허용하면 true, 아니면 PDF 에서 윤곽선으로 그린다(render.md R4).
    pub(crate) embeddable: bool,
}

/// 저장된 시안의 텍스트 요소를 `fonts_layout` 과 같은 검사·폰트 목록·render::layout 으로 줄을 나눈다(T9.8).
/// 없는 패밀리는 대체 순서(Pretendard → Noto Sans KR)로 그리고 그 레이아웃의 `fallback` 이 true.
#[cfg_attr(not(test), expect(dead_code, reason = "export 출력(F9)이 부른다"))]
pub(crate) fn layout_bundle(store: &FontStore, design: &Design) -> Result<LayoutBundle, AppError> {
    let inputs: Vec<TextInput> = design
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Text(t) => Some(text_input(t, e.w)),
            _ => None,
        })
        .collect();
    let (laid, fonts) = layout_fonts(store, &inputs)?;
    // file 칸은 고정 값: 업로드 패밀리 이름은 사용자 글이라 오류 params 에 넣지 않는다(T14.5).
    let broken = |why: String| {
        AppError::new(ErrorCode::FileBroken, &[("file", "fonts")])
            .with_cause(why)
            .fault()
    };
    let mut used: Vec<UsedFont> = Vec::new();
    for run in laid.iter().flat_map(|l| &l.lines).flat_map(|l| &l.runs) {
        if used.iter().any(|u| u.key == run.font) {
            continue;
        }
        let Some((_, _, bytes)) = fonts
            .iter()
            .find(|(f, w, _)| *f == run.font.family && *w == run.font.weight)
        else {
            return Err(broken("layout run font not in font set".to_owned()));
        };
        let info = font_info(bytes).map_err(|e| broken(format!("font info err={e}")))?;
        used.push(UsedFont {
            key: run.font.clone(),
            bytes: bytes.clone(),
            embeddable: info.embedding == Embedding::Allowed,
        });
    }
    let mut laid = laid.into_iter();
    let layouts = design
        .elements
        .iter()
        .map(|e| matches!(e.kind, ElementKind::Text(_)).then(|| laid.next())?)
        .collect();
    Ok(LayoutBundle {
        layouts,
        fonts: used,
    })
}

/// 화면 canvas/layoutMemo.ts `inputOf` 와 같은 대응(폭 = 요소 w).
fn text_input(t: &TextProps, w: u32) -> TextInput {
    TextInput {
        content: t.text.clone(),
        family: t.font.family.clone(),
        weight: t.font.weight,
        size: t.size as f32,
        line_height: t.line_height as f32,
        width: w as f32,
        align: match t.align {
            popeditor_core::Align::Left => Align::Left,
            popeditor_core::Align::Center => Align::Center,
            popeditor_core::Align::Right => Align::Right,
        },
    }
}

fn layout_all(store: &FontStore, texts: &[TextInput]) -> Result<Vec<TextLayout>, AppError> {
    layout_fonts(store, texts).map(|(layouts, _)| layouts)
}

/// 입력 검사 → 폰트 바이트 모으기(락은 FontStore 안에서만) → 요소마다 render::layout. 모은 폰트 바이트도 돌려준다.
fn layout_fonts(
    store: &FontStore,
    texts: &[TextInput],
) -> Result<(Vec<TextLayout>, Fonts), AppError> {
    check(texts)?;
    let fonts = font_bytes(store, texts);
    let mut set = FontSet::default();
    for (family, weight, data) in &fonts {
        set.insert(family, *weight, data);
    }
    let layouts = texts
        .iter()
        .map(|t| layout(t, &set).map_err(layout_error))
        .collect::<Result<_, _>>()?;
    Ok((layouts, fonts))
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
fn font_bytes(store: &FontStore, texts: &[TextInput]) -> Fonts {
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
