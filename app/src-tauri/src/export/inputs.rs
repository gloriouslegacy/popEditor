// export::inputs: projectId 하나로 출력 준비물을 모은다(s6-structure §2-3) — 저장된 시안·프리셋 → 폰트 묶음·레이아웃
// → scene → 이미지 원본 표(src 하나당 한 번 디코드) → 경고(F9). 파일 출력·인쇄 그림이 같은 Inputs 를 쓴다.
// 로그는 호출자 종단 한 줄(D6-1)이라 여기서는 원인만 싣는다. 오류 params 의 경로는 데이터 폴더 기준 상대 경로.
use std::collections::HashMap;

use popeditor_core::{
    design_warnings, Design, DesignWarning, ElementKind, ImageProps, ProjectMeta,
};
use popeditor_render::image_src::{self, ImageSrc, SrcError, SrcKind};
use popeditor_render::scene::{self, Scene};
use popeditor_render::FontKey;

use crate::error::{AppError, ErrorCode};
use crate::fonts::{self, FontStore, UsedFont};
use crate::projects::{read, ProjectStore};

#[derive(Debug)]
pub(crate) struct Inputs {
    /// 프로젝트 이름·프리셋 복사본(파일명 규칙·DPI·분할·출력 형식).
    pub(crate) meta: ProjectMeta,
    pub(crate) scene: Scene,
    /// 이미지 src(자산 키) → 읽은 원본.
    pub(crate) images: HashMap<String, ImageSrc>,
    /// 런이 쓴 폰트(key·bytes·embeddable, 중복 없음). PDF 는 그대로, raster 는 [`Inputs::raster_fonts`].
    pub(crate) fonts: Vec<UsedFont>,
    /// 시안 경고 → 폰트 대체(패밀리마다 한 번) → SVG 글자(한 번) 순.
    pub(crate) warnings: Vec<ExportWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExportWarning {
    Design(DesignWarning),
    /// W_FONT_FALLBACK — 레이아웃 `fallback`(화면 대체 폰트 표시와 같은 판정, 일부 글자 대체 포함).
    /// `font` 는 시안에 적힌 패밀리(폰트 목록에 보이는 이름 그대로).
    FontFallback {
        font: String,
    },
    /// W_SVG_TEXT_FONT — 글자가 든 SVG 가 있으면 내장 폰트로 그린다.
    SvgTextFont,
}

impl Inputs {
    /// raster 의 폰트 인자(scene 런과 같은 키 → 바이트).
    pub(crate) fn raster_fonts(&self) -> Vec<(FontKey, &[u8])> {
        self.fonts
            .iter()
            .map(|f| (f.key.clone(), &*f.bytes))
            .collect()
    }
}

/// 없거나 형식 밖 id = None, 손상 = E_FILE_BROKEN(projects 규칙). 이미지 자산 손상·없음 = E_FILE_BROKEN(fault),
/// 픽셀 상한(장당 limits `attachmentImageMaxPixels`·합계 `exportImagesMaxPixels`) 초과 = E_IMAGE_PIXELS.
pub(crate) fn gather(
    projects: &ProjectStore,
    fonts: &FontStore,
    id: &str,
) -> Result<Option<Inputs>, AppError> {
    let Some(opened) = read::open_for_export(projects, id)? else {
        return Ok(None);
    };
    let (meta, design) = (opened.meta, opened.design);
    let bundle = fonts::layout_bundle(fonts, &design)?;
    let mut warnings: Vec<ExportWarning> = design_warnings(&design, &meta.preset)
        .into_iter()
        .map(ExportWarning::Design)
        .collect();
    let mut layouts = HashMap::new();
    for (e, layout) in design.elements.iter().zip(bundle.layouts) {
        let (ElementKind::Text(t), Some(layout)) = (&e.kind, layout) else {
            continue;
        };
        let warning = ExportWarning::FontFallback {
            font: t.font.family.clone(),
        };
        if layout.fallback && !warnings.contains(&warning) {
            warnings.push(warning);
        }
        layouts.insert(e.id.clone(), layout);
    }
    let scene = scene::build(&design, &layouts).map_err(|e| {
        let file = format!("projects/{id}/design.json");
        AppError::new(ErrorCode::FileBroken, &[("file", &file)])
            .with_cause(format_args!("scene err={e}"))
            .fault()
    })?;
    let l = popeditor_core::limits::get();
    let caps = (l.attachment_image_max_pixels, l.export_images_max_pixels);
    let (images, svg_text) = load_images(projects, id, &design, caps)?;
    if svg_text {
        warnings.push(ExportWarning::SvgTextFont);
    }
    Ok(Some(Inputs {
        meta,
        scene,
        images,
        fonts: bundle.fonts,
        warnings,
    }))
}

/// 이미지 요소의 고유 src 마다 한 번 디코드한다. 디코드 전에 래스터 헤더 px 로 장당(`each`)·합계(`total`) 상한을
/// 먼저 본다(SVG 는 픽셀이 없어 합계 밖). 바이트를 모두 들고 있지 않으려고 사전 스캔과 디코드에서 두 번 읽는다.
/// SVG 글자는 앱 내장 폰트로만(F9 2026-12-16 결정). bool = 글자 든 SVG 있음.
fn load_images(
    store: &ProjectStore,
    id: &str,
    design: &Design,
    (each, total): (u64, u64),
) -> Result<(HashMap<String, ImageSrc>, bool), AppError> {
    let mut srcs: Vec<&str> = Vec::new();
    for e in &design.elements {
        if let ElementKind::Image(ImageProps { src: Some(src), .. }) = &e.kind {
            if !srcs.contains(&src.as_str()) {
                srcs.push(src);
            }
        }
    }
    let mut sum = 0u64;
    for src in srcs.iter().filter(|s| src_kind(s) != SrcKind::Svg) {
        let size = imagesize::blob_size(&read::asset(store, id, src)?)
            .map_err(|e| broken(id, src).with_cause(format_args!("image header err={e}")))?;
        let px = (size.width as u64).saturating_mul(size.height as u64);
        sum = sum.saturating_add(px);
        if px > each || sum > total {
            let limit = if px > each { each } else { total };
            return Err(too_many_pixels(id, src, limit)
                .with_cause(format_args!("image pixels over px={px} sum={sum}")));
        }
    }
    let svg_fonts = fonts::builtin_data();
    let mut images = HashMap::new();
    let mut svg_text = false;
    for src in srcs {
        let bytes = read::asset(store, id, src)?;
        let (img, text) = image_src::decode(&bytes, src_kind(src), each, &svg_fonts)
            .map_err(|e| decode_error(id, src, e))?;
        svg_text |= text;
        images.insert(src.to_owned(), img);
    }
    Ok((images, svg_text))
}

/// `read::asset` 이 png·jpg·svg 키만 읽으므로 그 밖 확장자는 오지 않는다.
fn src_kind(src: &str) -> SrcKind {
    match src.rsplit_once('.') {
        Some((_, "png")) => SrcKind::Png,
        Some((_, "jpg")) => SrcKind::Jpeg,
        _ => SrcKind::Svg,
    }
}

/// 픽셀 초과는 입력 거부(로고는 업로드 때 픽셀 상한이 없었다, §7), 그 밖은 자기 저장 파일 손상이라 fault.
fn decode_error(id: &str, src: &str, e: SrcError) -> AppError {
    let err = match &e {
        SrcError::TooManyPixels { max_pixels, .. } => too_many_pixels(id, src, *max_pixels),
        _ => broken(id, src),
    };
    err.with_cause(format_args!("image decode err={e}"))
}

fn too_many_pixels(id: &str, src: &str, limit: u64) -> AppError {
    let (file, limit) = (format!("projects/{id}/assets/{src}"), limit.to_string());
    AppError::new(
        ErrorCode::ImagePixels,
        &[("file", &file), ("limit", &limit)],
    )
}

fn broken(id: &str, src: &str) -> AppError {
    let file = format!("projects/{id}/assets/{src}");
    AppError::new(ErrorCode::FileBroken, &[("file", &file)]).fault()
}

#[cfg(test)]
#[path = "inputs_tests.rs"]
mod tests;
