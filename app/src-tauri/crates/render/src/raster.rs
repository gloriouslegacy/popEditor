//! 그릴 항목 목록 → RGBA 픽셀(render.md R1 raster·R4 띠 그리기). 캔버스를 출력 px 크기로 늘이거나 줄인다.
//! 요청 영역과 상관없이 늘 출력 맨 위부터 같은 가로 띠(`BAND` 행)로 그리고 영역만 잘라 낸다 —
//! tiny-skia 는 픽스맵 경계에서 경로를 잘라 안티에일리어싱이 조금 달라지므로, 띠를 고정해야
//! 타일·띠 높이가 달라도 같은 픽셀이 된다(F9 타일 이음 일치).

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use popeditor_core::Fit;
use tiny_skia::{
    Color, ColorU8, FillRule, FilterQuality, IntSize, Mask, Paint as SkPaint, Path, PathBuilder,
    Pattern, Pixmap, PixmapPaint, Rect as SkRect, SpreadMode, Stroke, Transform,
};

use crate::glyph::{self, GlyphError};
use crate::image_fit::shrink;
use crate::image_src::{ImageSrc, Rgba};
use crate::layout::FontKey;
use crate::scene::{self, Draw, Rect, Rgb, Scene, Stroke as SceneStroke};

/// 내부 띠 높이(출력 px 행). 바꾸면 안티에일리어싱 픽셀이 조금 바뀐다.
const BAND: u32 = 256;

/// 출력 px 좌표의 영역(왼쪽 위 x·y, 폭·높이).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RasterError {
    /// 출력·캔버스 크기가 0 이거나, 출력 한 변이 상한을 넘거나, 픽스맵을 만들 수 없을 만큼 크다.
    BadSize { width: u32, height: u32 },
    /// 영역이 비었거나 출력 밖으로 나간다.
    BadRegion(Region),
    /// 이미지 표에 없는 src.
    NoImage { src: String },
    /// 이미지 픽셀 수가 가로×세로와 맞지 않는다.
    BrokenImage { src: String },
    /// 폰트 목록에 없는 런 폰트.
    NoFont(FontKey),
    /// 폰트 바이트를 읽을 수 없다.
    BrokenFont(FontKey),
    /// 글리프 번호가 u16 을 넘는다.
    BadGlyph { font: FontKey, id: u32 },
}

impl fmt::Display for RasterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadSize { width, height } => write!(f, "bad output size {width}x{height}"),
            Self::BadRegion(r) => write!(f, "bad region {r:?}"),
            Self::NoImage { src } => write!(f, "image not loaded src={src:?}"),
            Self::BrokenImage { src } => write!(f, "image pixels do not match size src={src:?}"),
            Self::NoFont(k) => write!(f, "font not loaded font={k:?}"),
            Self::BrokenFont(k) => write!(f, "font broken font={k:?}"),
            Self::BadGlyph { font, id } => write!(f, "glyph out of range id={id} font={font:?}"),
        }
    }
}

impl std::error::Error for RasterError {}

/// 띠마다 다시 쓰는 준비물(경로·줄인 이미지 사본은 한 번만 만든다). place = 이미지 → 요소 좌표.
enum Prep<'a> {
    Shape {
        path: Path,
        fill: Option<Color>,
        stroke: Option<(Color, f32)>,
    },
    Raster {
        clip: Path,
        img: Arc<Pixmap>,
        place: Transform,
    },
    Svg {
        clip: Path,
        tree: &'a usvg::Tree,
        place: Transform,
    },
}

/// 한 장면을 한 출력 크기로 그리는 준비. 영역마다 [`Raster::region`] 을 부른다.
pub struct Raster<'a> {
    width: u32,
    height: u32,
    scale: Transform,
    /// (항목 행렬, 준비물) — 겹침 순서대로.
    items: Vec<(Transform, Prep<'a>)>,
}

/// 준비 중에 함께 쓰는 입력. copies = (src, 폭, 높이) → 줄인 사본(같은 이미지·같은 크기면 하나).
struct Inputs<'a, 'f> {
    fonts: &'f [(FontKey, &'f [u8])],
    images: &'a HashMap<String, ImageSrc>,
    /// 캔버스 px → 출력 px 배율(가로·세로 중 큰 쪽).
    k: f32,
    copies: HashMap<(&'a str, u32, u32), Arc<Pixmap>>,
}

impl<'a> Raster<'a> {
    /// fonts = 런 폰트(scene 의 FontKey 와 같은 키) → 바이트, images = 이미지 src → 읽은 원본.
    /// 출력 한 변이 `max_side`(호출부의 출력 상한)를 넘으면 BadSize.
    /// 래스터 이미지는 출력에 그려질 크기로 줄인 사본을 만들어 둔다(키우지 않음).
    pub fn new(
        scene: &Scene,
        fonts: &[(FontKey, &[u8])],
        images: &'a HashMap<String, ImageSrc>,
        width: u32,
        height: u32,
        max_side: u32,
    ) -> Result<Self, RasterError> {
        let empty = width == 0 || height == 0 || scene.width == 0 || scene.height == 0;
        if empty || width > max_side || height > max_side {
            return Err(RasterError::BadSize { width, height });
        }
        let sx = width as f32 / scene.width as f32;
        let sy = height as f32 / scene.height as f32;
        let mut inputs = Inputs {
            fonts,
            images,
            k: sx.max(sy),
            copies: HashMap::new(),
        };
        let mut items = Vec::new();
        for item in &scene.items {
            if let Some(p) = inputs.prepare(&item.draw)? {
                let m = item.matrix;
                items.push((Transform::from_row(m.a, m.b, m.c, m.d, m.e, m.f), p));
            }
        }
        Ok(Self {
            width,
            height,
            scale: Transform::from_scale(sx, sy),
            items,
        })
    }

    /// 출력 px 영역의 RGBA(직선 알파, 행 우선).
    pub fn region(&self, r: Region) -> Result<Rgba, RasterError> {
        let bad = || RasterError::BadRegion(r);
        let end = |start: u32, len: u32, max: u32| {
            start.checked_add(len).filter(|&e| len > 0 && e <= max)
        };
        end(r.x, r.w, self.width).ok_or_else(bad)?;
        let bottom = end(r.y, r.h, self.height).ok_or_else(bad)?;
        let cap = (r.w as usize * 4)
            .checked_mul(r.h as usize)
            .ok_or_else(bad)?;
        let mut pixels = Vec::with_capacity(cap);
        let mut top = r.y / BAND * BAND;
        while top < bottom {
            let band = self.band(top)?;
            for y in r.y.max(top)..bottom.min(top + band.height()) {
                let start = (y - top) as usize * self.width as usize + r.x as usize;
                let row = band
                    .pixels()
                    .get(start..start + r.w as usize)
                    .ok_or_else(bad)?;
                pixels.extend(row.iter().flat_map(|p| {
                    let c = p.demultiply();
                    [c.red(), c.green(), c.blue(), c.alpha()]
                }));
            }
            top = top.saturating_add(BAND);
        }
        Ok(Rgba {
            width: r.w,
            height: r.h,
            pixels,
        })
    }

    /// 출력 행 `top` 부터의 띠 하나(폭 = 출력 폭).
    fn band(&self, top: u32) -> Result<Pixmap, RasterError> {
        let mut pix = new_pixmap(self.width, BAND.min(self.height - top))?;
        let view = Transform::from_translate(0.0, -(top as f32)).pre_concat(self.scale);
        for (ts, item) in &self.items {
            item.draw(&mut pix, view.pre_concat(*ts))?;
        }
        Ok(pix)
    }
}

impl Prep<'_> {
    /// ts = 요소 좌표 → 띠 픽셀.
    fn draw(&self, pix: &mut Pixmap, ts: Transform) -> Result<(), RasterError> {
        match self {
            Self::Shape { path, fill, stroke } => {
                if let Some(c) = fill {
                    pix.fill_path(path, &solid(*c), FillRule::Winding, ts, None);
                }
                if let Some((c, width)) = stroke {
                    let st = Stroke {
                        width: *width,
                        ..Stroke::default()
                    };
                    pix.stroke_path(path, &solid(*c), &st, ts, None);
                }
            }
            Self::Raster { clip, img, place } => {
                let (img, quality) = (Pixmap::as_ref(img), FilterQuality::Bilinear);
                let paint = SkPaint {
                    shader: Pattern::new(img, SpreadMode::Pad, quality, 1.0, *place),
                    ..SkPaint::default()
                };
                pix.fill_path(clip, &paint, FillRule::Winding, ts, None);
            }
            Self::Svg { clip, tree, place } => {
                let mut layer = new_pixmap(pix.width(), pix.height())?;
                // shortcut: SVG 안 data PNG·JPEG 는 그리지 않음(resvg raster-images 를 켜면 gif·webp 크레이트가 새로 듦), krilla raster-images 가 들어오는 PDF 발주(B6) 때 켬.
                resvg::render(tree, ts.pre_concat(*place), &mut layer.as_mut());
                let mut mask = new_mask(pix.width(), pix.height())?;
                mask.fill_path(clip, FillRule::Winding, true, ts);
                let (plain, id) = (PixmapPaint::default(), Transform::identity());
                pix.draw_pixmap(0, 0, layer.as_ref(), &plain, id, Some(&mask));
            }
        }
        Ok(())
    }
}

impl<'a> Inputs<'a, '_> {
    fn prepare(&mut self, draw: &Draw) -> Result<Option<Prep<'a>>, RasterError> {
        let shape = |path: Option<Path>, fill: Option<Rgb>, stroke: Option<SceneStroke>| {
            path.map(|path| Prep::Shape {
                path,
                fill: fill.map(color),
                stroke: stroke.map(|s| (color(s.color), s.width)),
            })
        };
        Ok(match draw {
            Draw::Rect { paint, .. } | Draw::Ellipse { paint, .. } | Draw::Path { paint, .. } => {
                shape(glyph::shape_path(draw), paint.fill, paint.stroke)
            }
            // 선에는 칠할 면이 없다(SVG line 의 fill 은 보이지 않음).
            Draw::Line { paint, .. } => shape(glyph::shape_path(draw), None, paint.stroke),
            Draw::Glyphs(run) => {
                let key = || run.font.clone();
                let (_, font) = self
                    .fonts
                    .iter()
                    .find(|(k, _)| *k == run.font)
                    .ok_or_else(|| RasterError::NoFont(key()))?;
                let path = glyph::run_path(font, run).map_err(|e| match e {
                    GlyphError::BrokenFont => RasterError::BrokenFont(key()),
                    GlyphError::BadId(id) => RasterError::BadGlyph { font: key(), id },
                })?;
                shape(path, Some(run.color), None)
            }
            Draw::Image { src, rect, fit } => self.image(src, *rect, fit)?,
        })
    }

    /// 이미지를 fit 자리(`scene::fit_rect`)에 놓고 상자와 겹치는 곳만 그린다(cover 는 상자 밖을 자름).
    /// 겹치는 곳이 없으면 None.
    fn image(&mut self, src: &str, bx: Rect, fit: &Fit) -> Result<Option<Prep<'a>>, RasterError> {
        let broken = || RasterError::BrokenImage {
            src: src.to_owned(),
        };
        let no_image = || RasterError::NoImage {
            src: src.to_owned(),
        };
        let (key, img) = self.images.get_key_value(src).ok_or_else(no_image)?;
        let (iw, ih) = match img {
            ImageSrc::Raster(r) if r.width == 0 || r.height == 0 => return Err(broken()),
            ImageSrc::Raster(r) => (r.width as f32, r.height as f32),
            ImageSrc::Svg(tree) => (tree.size().width(), tree.size().height()),
        };
        let f = scene::fit_rect(fit, bx, iw, ih);
        let Some(clip) = SkRect::from_ltrb(
            f.x.max(bx.x),
            f.y.max(bx.y),
            (f.x + f.w).min(bx.x + bx.w),
            (f.y + f.h).min(bx.y + bx.h),
        ) else {
            return Ok(None);
        };
        let clip = PathBuilder::from_rect(clip);
        let place = |w: f32, h: f32| Transform::from_row(f.w / w, 0.0, 0.0, f.h / h, f.x, f.y);
        Ok(Some(match img {
            ImageSrc::Raster(r) => {
                let tw = ((f.w * self.k).ceil() as u32).clamp(1, r.width);
                let th = ((f.h * self.k).ceil() as u32).clamp(1, r.height);
                let img = match self.copies.entry((key, tw, th)) {
                    Entry::Occupied(e) => Arc::clone(e.get()),
                    Entry::Vacant(e) => {
                        Arc::clone(e.insert(Arc::new(reduced(r, tw, th).ok_or_else(broken)?)))
                    }
                };
                let place = place(tw as f32, th as f32);
                Prep::Raster { clip, img, place }
            }
            ImageSrc::Svg(tree) => {
                let place = place(iw, ih);
                Prep::Svg { clip, tree, place }
            }
        }))
    }
}

/// tw×th(1 ≤ · ≤ 원본, 원본 크기 0 아님)로 줄인 미리 곱한 알파 사본. 줄이면 행마다 미리 곱하고 가로부터 줄여 원본 크기 사본을
/// 만들지 않는다(`shrink` 와 같은 가로 → 세로 순서라 결과도 같다). 픽셀 수가 크기와 안 맞으면 None.
fn reduced(r: &Rgba, tw: u32, th: u32) -> Option<Pixmap> {
    let row_len = (r.width as usize).checked_mul(4)?;
    if row_len.checked_mul(r.height as usize)? != r.pixels.len() {
        return None;
    }
    let mut mid = Vec::with_capacity((tw as usize * 4).checked_mul(r.height as usize)?);
    for row in r.pixels.chunks_exact(row_len) {
        let (px, _) = row.as_chunks::<4>();
        let pre: Vec<u8> = px.iter().flat_map(premultiply).collect();
        mid.extend(shrink(&pre, (r.width, 1), (tw, 1), 4));
    }
    let data = if th == r.height {
        mid
    } else {
        shrink(&mid, (tw, r.height), (tw, th), 4)
    };
    Pixmap::from_vec(data, IntSize::from_wh(tw, th)?)
}

fn premultiply(&[r, g, b, a]: &[u8; 4]) -> [u8; 4] {
    let c = ColorU8::from_rgba(r, g, b, a).premultiply();
    [c.red(), c.green(), c.blue(), c.alpha()]
}

fn new_pixmap(width: u32, height: u32) -> Result<Pixmap, RasterError> {
    Pixmap::new(width, height).ok_or(RasterError::BadSize { width, height })
}

fn new_mask(width: u32, height: u32) -> Result<Mask, RasterError> {
    Mask::new(width, height).ok_or(RasterError::BadSize { width, height })
}

fn color([r, g, b]: Rgb) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

fn solid(c: Color) -> SkPaint<'static> {
    let mut p = SkPaint::default();
    p.set_color(c);
    p
}
