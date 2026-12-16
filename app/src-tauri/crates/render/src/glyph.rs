//! 글리프·도형 윤곽 → 경로(render.md R1 raster, R4 PDF 윤곽선 대체가 함께 쓴다).
//! 글리프 위치는 scene 의 PlacedGlyph(기준선 위 펜 위치, 캔버스 px) 그대로다.

use crate::path_d::PathSeg;
use crate::scene::{Draw, GlyphRun, Rect};
use tiny_skia::{Path, PathBuilder, Rect as SkRect};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// 4분의 1 타원 호를 3차 곡선으로 근사하는 계수.
const KAPPA: f32 = 0.552_284_8;

#[derive(Debug)]
pub(crate) enum GlyphError {
    /// 폰트 바이트를 읽을 수 없다.
    BrokenFont,
    /// 글리프 번호가 u16 을 넘는다(폰트의 글리프 수와는 대조하지 않음 — 없는 번호는 윤곽 없이 건너뜀).
    BadId(u32),
}

/// 런의 모든 글리프 윤곽을 캔버스 px 경로 하나로 모은다. 윤곽이 하나도 없으면(공백뿐) None.
pub(crate) fn run_path(font: &[u8], run: &GlyphRun) -> Result<Option<Path>, GlyphError> {
    let face = Face::parse(font, 0).map_err(|_| GlyphError::BrokenFont)?;
    let mut pb = PathBuilder::new();
    let s = run.size / f32::from(face.units_per_em());
    for g in &run.glyphs {
        let id = u16::try_from(g.id).map_err(|_| GlyphError::BadId(g.id))?;
        let mut outline = Outline {
            pb: &mut pb,
            x: g.x,
            y: g.y,
            s,
        };
        face.outline_glyph(GlyphId(id), &mut outline);
    }
    Ok(pb.finish())
}

/// 도형 항목(사각형·타원·선·path)의 경로(요소 좌표). 도형이 아니거나 그릴 것이 없으면 None
/// (폭·높이 0 인 사각형·타원은 SVG 처럼 그리지 않음).
pub(crate) fn shape_path(draw: &Draw) -> Option<Path> {
    match draw {
        Draw::Rect { rect, rx, ry, .. } => rect_path(*rect, *rx, *ry),
        Draw::Ellipse { cx, cy, rx, ry, .. } => {
            SkRect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0).and_then(PathBuilder::from_oval)
        }
        Draw::Line { x1, y1, x2, y2, .. } => {
            let mut pb = PathBuilder::new();
            pb.move_to(*x1, *y1);
            pb.line_to(*x2, *y2);
            pb.finish()
        }
        Draw::Path { segs, .. } => seg_path(segs),
        Draw::Image { .. } | Draw::Glyphs(_) => None,
    }
}

/// SVG rect: rx·ry 가 둘 다 0 보다 크면 모서리를 타원 호로 둥글린다.
fn rect_path(r: Rect, rx: f32, ry: f32) -> Option<Path> {
    let sk = SkRect::from_xywh(r.x, r.y, r.w, r.h)?;
    if rx <= 0.0 || ry <= 0.0 {
        return Some(PathBuilder::from_rect(sk));
    }
    let (x0, y0, x1, y1) = (sk.left(), sk.top(), sk.right(), sk.bottom());
    let (kx, ky) = (rx * KAPPA, ry * KAPPA);
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + rx, y0);
    pb.line_to(x1 - rx, y0);
    pb.cubic_to(x1 - rx + kx, y0, x1, y0 + ry - ky, x1, y0 + ry);
    pb.line_to(x1, y1 - ry);
    pb.cubic_to(x1, y1 - ry + ky, x1 - rx + kx, y1, x1 - rx, y1);
    pb.line_to(x0 + rx, y1);
    pb.cubic_to(x0 + rx - kx, y1, x0, y1 - ry + ky, x0, y1 - ry);
    pb.line_to(x0, y0 + ry);
    pb.cubic_to(x0, y0 + ry - ky, x0 + rx - kx, y0, x0 + rx, y0);
    pb.close();
    pb.finish()
}

fn seg_path(segs: &[PathSeg]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for s in segs {
        match *s {
            PathSeg::MoveTo(x, y) => pb.move_to(x, y),
            PathSeg::LineTo(x, y) => pb.line_to(x, y),
            PathSeg::QuadTo(x1, y1, x, y) => pb.quad_to(x1, y1, x, y),
            PathSeg::CubicTo(x1, y1, x2, y2, x, y) => pb.cubic_to(x1, y1, x2, y2, x, y),
            PathSeg::Close => pb.close(),
        }
    }
    pb.finish()
}

/// 폰트 단위(y 위쪽) → 캔버스 px(y 아래쪽).
struct Outline<'a> {
    pb: &'a mut PathBuilder,
    x: f32,
    y: f32,
    s: f32,
}

impl Outline<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.s, self.y - y * self.s)
    }
}

impl OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.p(x, y);
        self.pb.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.p(x, y);
        self.pb.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.p(x1, y1), self.p(x, y));
        self.pb.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.pb.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}
