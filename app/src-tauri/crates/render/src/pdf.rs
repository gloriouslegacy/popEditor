//! 그릴 항목 목록 → PDF 바이트(render.md R1 pdf·R4). 페이지 = 출력 px × 72/DPI pt(= px÷DPI×25.4mm),
//! 글자는 서브셋 포함 + ToUnicode, 포함 금지 폰트는 윤곽선 경로(pdf_text), 도형은 벡터 경로, 래스터 이미지는
//! 원본 해상도 그대로, SVG 이미지는 krilla-svg 로 벡터. .ai 는 호출부가 같은 바이트를 확장자만 바꿔 쓴다.
//! krilla 표면은 push·pop 이 맞지 않은 채 버려지면 패닉하므로, 실패할 수 있는 준비를 모두 끝낸 뒤에 그린다.

use std::collections::HashMap;
use std::fmt;

use krilla::color::rgb;
use krilla::geom::{Path, PathBuilder, Rect as PdfRect, Size, Transform};
use krilla::image::Image;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, Stroke};
use krilla::surface::Surface;
use krilla::Document;
use krilla_svg::{SurfaceExt, SvgSettings};
use popeditor_core::Fit;
use tiny_skia::PathSegment;

use crate::glyph;
use crate::image_src::{ImageSrc, Rgba};
use crate::layout::FontKey;
use crate::pdf_text::{Fonts, RunPrep, TextRun};
use crate::scene::{self, Draw, Item, Rect, Rgb, Scene, Stroke as SceneStroke};

/// 인치당 mm × 10(core preset_warnings 와 같은 정수 식).
const MM_PER_INCH_X10: u64 = 254;
/// SVG 기본 stroke-miterlimit(화면·raster 와 같은 모서리).
const MITER_LIMIT: f32 = 4.0;
/// SVG 필터는 krilla-svg 가 그림으로 바꿔 넣는다 — 배율 1 로 그 그림 크기(메모리)를 SVG 크기에 묶는다.
const SVG: SvgSettings = SvgSettings {
    embed_text: true,
    filter_scale: 1.0,
};

/// 런 폰트 하나. embeddable = fsType 이 포함을 허용하면 true, 아니면 윤곽선으로 그린다.
#[derive(Debug, Clone)]
pub struct PdfFont<'f> {
    pub key: FontKey,
    pub bytes: &'f [u8],
    pub embeddable: bool,
}

/// PDF 바이트와 윤곽선으로 바꾼 폰트(처음 쓴 순서, 중복 없음 — W_FONT_OUTLINED).
#[derive(Debug)]
pub struct Pdf {
    pub bytes: Vec<u8>,
    pub outlined: Vec<FontKey>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PdfError {
    /// 출력·캔버스 크기가 0 이거나, 페이지를 만들 수 없거나, 항목의 행렬·글자 크기·선 폭이 유한하지 않다
    /// (글자 크기는 0 이하도).
    BadSize { width: u32, height: u32 },
    /// 페이지 긴 변이 `max_mm` 을 넘는다(DPI 0 포함).
    PageTooLarge { dpi: u32, max_mm: u32 },
    /// 이미지 표에 없는 src.
    NoImage { src: String },
    /// 이미지 크기가 0 이거나 픽셀 수가 가로×세로와 맞지 않는다.
    BrokenImage { src: String },
    /// 폰트 목록에 없는 런 폰트.
    NoFont(FontKey),
    /// 폰트 바이트를 읽을 수 없다.
    BrokenFont(FontKey),
    /// 글리프 번호가 폰트의 글리프 수를 넘는다.
    BadGlyph { font: FontKey, id: u32 },
    /// 글리프 cluster 가 런 글자의 글자 경계가 아니다.
    BadCluster { font: FontKey },
    /// krilla-svg 가 SVG 이미지를 그리지 못했다(raster 는 그리는데 PDF 만 빠지지 않게 거부).
    Svg { src: String },
    /// PDF 직렬화(폰트 서브셋 등) 실패.
    Write(krilla::error::KrillaError),
}

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadSize { width, height } => write!(f, "bad output size {width}x{height}"),
            Self::PageTooLarge { dpi, max_mm } => {
                write!(f, "pdf page too large dpi={dpi} max_mm={max_mm}")
            }
            Self::NoImage { src } => write!(f, "image not loaded src={src:?}"),
            Self::BrokenImage { src } => write!(f, "image pixels do not match size src={src:?}"),
            Self::NoFont(k) => write!(f, "font not loaded font={k:?}"),
            Self::BrokenFont(k) => write!(f, "font broken font={k:?}"),
            Self::BadGlyph { font, id } => write!(f, "glyph out of range id={id} font={font:?}"),
            Self::BadCluster { font } => write!(f, "glyph cluster not in run text font={font:?}"),
            Self::Svg { src } => write!(f, "svg image not drawn src={src:?}"),
            Self::Write(e) => write!(f, "pdf write failed: {e}"),
        }
    }
}

impl std::error::Error for PdfError {}

/// 준비가 끝난 그리기 하나(push·pop 이 늘 맞는다). at = 이미지 자리 왼쪽 위로 옮김.
enum Prep<'a> {
    Shape {
        path: Path,
        fill: Option<Fill>,
        stroke: Option<Stroke>,
    },
    Text(TextRun<'a>, Fill),
    Picture {
        clip: Path,
        at: Transform,
        size: Size,
        pic: Pic<'a>,
    },
}

/// 이미지 내용: 래스터는 원본 픽셀 그대로의 PDF 이미지, SVG 는 (src, 트리).
enum Pic<'a> {
    Raster(Image),
    Svg(&'a str, &'a usvg::Tree),
}

/// 출력 width×height px 를 `dpi` 로 한 페이지에 그린다. 긴 변 ÷ DPI × 25.4 가 `max_mm`(호출부의
/// limits `pdfPageMaxMm`)을 넘으면 PageTooLarge. fonts = 런 폰트(scene 의 FontKey 와 같은 키),
/// images = 이미지 src → 읽은 원본.
pub fn write(
    scene: &Scene,
    fonts: &[PdfFont<'_>],
    images: &HashMap<String, ImageSrc>,
    (width, height): (u32, u32),
    dpi: u32,
    max_mm: u32,
) -> Result<Pdf, PdfError> {
    let bad_size = PdfError::BadSize { width, height };
    let empty = width == 0 || height == 0 || scene.width == 0 || scene.height == 0;
    if empty || !scene.items.iter().all(finite) {
        return Err(bad_size);
    }
    let side_x10 = u64::from(width.max(height)) * MM_PER_INCH_X10;
    if side_x10 > u64::from(max_mm) * 10 * u64::from(dpi) {
        return Err(PdfError::PageTooLarge { dpi, max_mm });
    }
    let k = 72.0 / dpi as f32;
    let (pw, ph) = (width as f32 * k, height as f32 * k);
    let settings = PageSettings::from_wh(pw, ph).ok_or(bad_size)?;
    let mut fonts = Fonts::new(fonts);
    let mut cache = HashMap::new();
    let mut preps = Vec::with_capacity(scene.items.len());
    for item in &scene.items {
        if let Some(p) = prepare(&item.draw, &mut fonts, images, &mut cache)? {
            let m = item.matrix;
            preps.push((Transform::from_row(m.a, m.b, m.c, m.d, m.e, m.f), p));
        }
    }
    let mut doc = Document::new();
    let mut page = doc.start_page_with(settings);
    let mut s = page.surface();
    let scale = Transform::from_scale(pw / scene.width as f32, ph / scene.height as f32);
    s.push_transform(&scale);
    let mut drawn = Ok(());
    for (ts, p) in &preps {
        s.push_transform(ts);
        drawn = drawn.and(p.draw(&mut s));
        s.pop();
    }
    s.pop();
    s.finish();
    page.finish();
    drawn?;
    let (bytes, outlined) = (doc.finish().map_err(PdfError::Write)?, fonts.outlined);
    Ok(Pdf { bytes, outlined })
}

fn prepare<'a>(
    draw: &'a Draw,
    fonts: &mut Fonts<'_>,
    images: &'a HashMap<String, ImageSrc>,
    cache: &mut HashMap<&'a str, Image>,
) -> Result<Option<Prep<'a>>, PdfError> {
    let shape = |fill: Option<Rgb>, stroke: Option<SceneStroke>| {
        glyph::shape_path(draw)
            .and_then(|p| pdf_path(&p))
            .map(|path| Prep::Shape {
                path,
                fill: fill.map(solid),
                stroke: stroke.map(|s| Stroke {
                    paint: rgb::Color::new(s.color[0], s.color[1], s.color[2]).into(),
                    width: s.width,
                    miter_limit: MITER_LIMIT,
                    ..Stroke::default()
                }),
            })
    };
    Ok(match draw {
        Draw::Rect { paint, .. } | Draw::Ellipse { paint, .. } | Draw::Path { paint, .. } => {
            shape(paint.fill, paint.stroke)
        }
        // 선에는 칠할 면이 없다(SVG line 의 fill 은 보이지 않음).
        Draw::Line { paint, .. } => shape(None, paint.stroke),
        Draw::Glyphs(run) => match fonts.run(run)? {
            RunPrep::Text(text) => Some(Prep::Text(text, solid(run.color))),
            RunPrep::Path(outline) => outline.and_then(|p| pdf_path(&p)).map(|path| Prep::Shape {
                path,
                fill: Some(solid(run.color)),
                stroke: None,
            }),
        },
        Draw::Image { src, rect, fit } => image(src, *rect, fit, images, cache)?,
    })
}

/// 이미지를 fit 자리(`scene::fit_rect`)에 놓고 상자와 겹치는 곳만 그린다(raster 와 같은 자리·자르기).
/// 겹치는 곳이 없으면 None.
fn image<'a>(
    src: &'a str,
    bx: Rect,
    fit: &Fit,
    images: &'a HashMap<String, ImageSrc>,
    cache: &mut HashMap<&'a str, Image>,
) -> Result<Option<Prep<'a>>, PdfError> {
    let owned = || src.to_owned();
    let img = images
        .get(src)
        .ok_or_else(|| PdfError::NoImage { src: owned() })?;
    let (iw, ih) = match img {
        ImageSrc::Raster(r) if !whole(r) => return Err(PdfError::BrokenImage { src: owned() }),
        ImageSrc::Raster(r) => (r.width as f32, r.height as f32),
        ImageSrc::Svg(tree) => (tree.size().width(), tree.size().height()),
    };
    let f = scene::fit_rect(fit, bx, iw, ih);
    let clip = PdfRect::from_ltrb(
        f.x.max(bx.x),
        f.y.max(bx.y),
        (f.x + f.w).min(bx.x + bx.w),
        (f.y + f.h).min(bx.y + bx.h),
    );
    let (Some(clip), Some(size)) = (clip, Size::from_wh(f.w, f.h)) else {
        return Ok(None);
    };
    let mut pb = PathBuilder::new();
    pb.push_rect(clip);
    Ok(pb.finish().map(|clip| Prep::Picture {
        clip,
        at: Transform::from_translate(f.x, f.y),
        size,
        pic: pic(src, img, cache),
    }))
}

/// 래스터는 원본 픽셀 그대로 src 마다 한 번만 PDF 이미지로 만든다(같은 src 는 같은 이미지 객체).
fn pic<'a>(src: &'a str, img: &'a ImageSrc, cache: &mut HashMap<&'a str, Image>) -> Pic<'a> {
    match img {
        ImageSrc::Raster(r) => Pic::Raster(
            cache
                .entry(src)
                .or_insert_with(|| Image::from_rgba8(r.pixels.clone(), r.width, r.height))
                .clone(),
        ),
        ImageSrc::Svg(tree) => Pic::Svg(src, tree),
    }
}

/// 손댈 수 없는 행렬·글자 크기·선 폭(무한·NaN, 글자 크기 0 이하)이 없다.
fn finite(item: &Item) -> bool {
    let m = item.matrix;
    let ok = match &item.draw {
        Draw::Glyphs(run) => run.size.is_finite() && run.size > 0.0,
        Draw::Rect { paint, .. }
        | Draw::Ellipse { paint, .. }
        | Draw::Line { paint, .. }
        | Draw::Path { paint, .. } => paint.stroke.is_none_or(|s| s.width.is_finite()),
        Draw::Image { .. } => true,
    };
    ok && [m.a, m.b, m.c, m.d, m.e, m.f].iter().all(|v| v.is_finite())
}

impl Prep<'_> {
    /// push 한 것은 모두 pop 한 뒤에 SVG 실패를 돌려준다.
    fn draw(&self, s: &mut Surface<'_>) -> Result<(), PdfError> {
        match self {
            Self::Shape { path, fill, stroke } => {
                s.set_fill(fill.clone());
                s.set_stroke(stroke.clone());
                s.draw_path(path);
            }
            Self::Text(run, fill) => {
                s.set_fill(Some(fill.clone()));
                s.set_stroke(None);
                run.draw(s);
            }
            Self::Picture {
                clip,
                at,
                size,
                pic,
            } => {
                s.push_clip_path(clip, &FillRule::NonZero);
                s.push_transform(at);
                let drawn = match pic {
                    Pic::Raster(img) => {
                        s.draw_image(img.clone(), *size);
                        true
                    }
                    Pic::Svg(_, tree) => s.draw_svg(tree, *size, SVG).is_some(),
                };
                s.pop();
                s.pop();
                if let (false, Pic::Svg(src, _)) = (drawn, pic) {
                    let src = (*src).to_owned();
                    return Err(PdfError::Svg { src });
                }
            }
        }
        Ok(())
    }
}

/// 가로·세로가 0 이 아니고 픽셀 수가 가로×세로×4 와 같다.
fn whole(r: &Rgba) -> bool {
    let want = (r.width as usize)
        .checked_mul(r.height as usize)
        .and_then(|n| n.checked_mul(4));
    r.width > 0 && r.height > 0 && want == Some(r.pixels.len())
}

fn solid([r, g, b]: Rgb) -> Fill {
    Fill {
        paint: rgb::Color::new(r, g, b).into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    }
}

/// tiny-skia 경로(glyph 모듈) → krilla 경로. 점이 없으면 None.
fn pdf_path(p: &tiny_skia::Path) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for seg in p.segments() {
        match seg {
            PathSegment::MoveTo(a) => pb.move_to(a.x, a.y),
            PathSegment::LineTo(a) => pb.line_to(a.x, a.y),
            PathSegment::QuadTo(a, b) => pb.quad_to(a.x, a.y, b.x, b.y),
            PathSegment::CubicTo(a, b, c) => pb.cubic_to(a.x, a.y, b.x, b.y, c.x, c.y),
            PathSegment::Close => pb.close(),
        }
    }
    pb.finish()
}
