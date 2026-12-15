//! 시안 + 레이아웃 → 그릴 항목 목록(render.md R1 scene). 수식은 화면 app/src/canvas/svg.ts 와 같다 —
//! 한쪽을 바꾸면 다른 쪽도 바꾼다. 좌표는 캔버스 px, 요소 회전은 항목마다 행렬로 둔다.

use crate::layout::{FontKey, TextLayout};
use crate::path_d::{self, PathError, PathSeg};
use popeditor_core::{Design, Element, ElementKind, Fit, Geom, ShapeProps, TextProps};
use std::collections::HashMap;
use std::fmt;

pub type Rgb = [u8; 3];

/// SVG `matrix(a b c d e f)`: x' = a·x + c·y + e, y' = b·x + d·y + f.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Matrix {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub color: Rgb,
    pub width: f32,
}

/// None = 그리지 않음(SVG `none`). 두께 0 인 선은 SVG 처럼 None.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    pub fill: Option<Rgb>,
    pub stroke: Option<Stroke>,
}

/// 글리프 하나의 펜 위치(기준선 위 원점, 캔버스 px). cluster = 런 text 안의 바이트 위치.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedGlyph {
    pub id: u32,
    pub cluster: usize,
    pub x: f32,
    pub y: f32,
}

/// 레이아웃 런 하나. size = 요소 글자 크기(px), text = 런이 그리는 글자.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphRun {
    pub font: FontKey,
    pub size: f32,
    pub color: Rgb,
    pub text: String,
    pub glyphs: Vec<PlacedGlyph>,
}

#[derive(Debug, Clone)]
pub enum Draw {
    /// rx·ry 는 SVG 처럼 상자 반폭·반높이로 줄인 값.
    Rect {
        rect: Rect,
        rx: f32,
        ry: f32,
        paint: Paint,
    },
    Ellipse {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        paint: Paint,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        paint: Paint,
    },
    /// 요소 상자 기준 좌표 — 상자 위치 translate 는 항목 행렬에 들어 있다.
    Path {
        segs: Vec<PathSeg>,
        paint: Paint,
    },
    /// 이미지 자리 = 요소 상자. 그린 자리는 [`fit_rect`], cover 는 상자 밖을 자른다.
    Image {
        src: String,
        rect: Rect,
        fit: Fit,
    },
    Glyphs(GlyphRun),
}

#[derive(Debug, Clone)]
pub struct Item {
    pub matrix: Matrix,
    pub draw: Draw,
}

/// 캔버스 크기와 겹침 순서대로의 항목(맨 앞 = 배경 사각형).
#[derive(Debug, Clone)]
pub struct Scene {
    pub width: u32,
    pub height: u32,
    pub items: Vec<Item>,
}

/// id = 요소 id, 캔버스 배경이면 "canvas".
#[derive(Debug, Clone, PartialEq)]
pub enum SceneError {
    BadColor {
        id: String,
    },
    /// 텍스트 요소의 레이아웃이 없다 — 출력에서 글자를 빠뜨리지 않으려고 거부한다.
    NoLayout {
        id: String,
    },
    /// 레이아웃 범위가 요소 글자와 맞지 않는다(다른 글자로 계산한 레이아웃).
    LayoutMismatch {
        id: String,
    },
    BadPath {
        id: String,
        err: PathError,
    },
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadColor { id } => write!(f, "bad color id={id:?}"),
            Self::NoLayout { id } => write!(f, "no layout id={id:?}"),
            Self::LayoutMismatch { id } => write!(f, "layout does not match text id={id:?}"),
            Self::BadPath { id, err } => write!(f, "{err} id={id:?}"),
        }
    }
}

impl std::error::Error for SceneError {}

/// 텍스트 요소 id → 레이아웃(`fonts_layout` 과 같은 결과). 빈 이미지 자리(src null)는 그리지 않는다.
/// aiNote·role 처럼 보이지 않는 칸은 읽지 않는다.
pub fn build(design: &Design, layouts: &HashMap<String, TextLayout>) -> Result<Scene, SceneError> {
    let c = &design.canvas;
    let background = Item {
        matrix: Matrix::IDENTITY,
        draw: Draw::Rect {
            rect: Rect {
                x: 0.0,
                y: 0.0,
                w: c.w as f32,
                h: c.h as f32,
            },
            rx: 0.0,
            ry: 0.0,
            paint: Paint {
                fill: Some(rgb(&c.background, "canvas")?),
                stroke: None,
            },
        },
    };
    let mut items = vec![background];
    for el in &design.elements {
        let mut matrix = matrix_of(el, 0.0, 0.0);
        let draws = match &el.kind {
            ElementKind::Image(img) => img
                .src
                .iter()
                .map(|src| Draw::Image {
                    src: src.clone(),
                    rect: box_of(el),
                    fit: img.fit.clone(),
                })
                .collect(),
            ElementKind::Shape(s) => {
                if let Geom::Path { .. } = s.geom {
                    matrix = matrix_of(el, f64::from(el.x), f64::from(el.y));
                }
                vec![shape(el, s)?]
            }
            ElementKind::Text(t) => {
                let layout = layouts
                    .get(&el.id)
                    .ok_or_else(|| SceneError::NoLayout { id: el.id.clone() })?;
                glyph_runs(el, t, layout)?
            }
        };
        items.extend(draws.into_iter().map(|draw| Item { matrix, draw }));
    }
    Ok(Scene {
        width: c.w,
        height: c.h,
        items,
    })
}

/// 원래 크기 iw×ih(> 0) 인 이미지를 상자에 놓을 자리. svg.ts 의 preserveAspectRatio 와 같다:
/// cover = xMidYMid slice, contain = xMidYMid meet, fill = none.
pub fn fit_rect(fit: &Fit, bx: Rect, iw: f32, ih: f32) -> Rect {
    let (sx, sy) = (bx.w / iw, bx.h / ih);
    let s = match fit {
        Fit::Fill => return bx,
        Fit::Cover => sx.max(sy),
        Fit::Contain => sx.min(sy),
    };
    let (w, h) = (iw * s, ih * s);
    Rect {
        x: bx.x + (bx.w - w) / 2.0,
        y: bx.y + (bx.h - h) / 2.0,
        w,
        h,
    }
}

/// svg.ts transformOf 의 `rotate(r cx cy)`(상자 중심, 시계 방향) 뒤에 `translate(tx ty)` 를 곱한 행렬.
fn matrix_of(el: &Element, tx: f64, ty: f64) -> Matrix {
    let (sin, cos) = el.rotation.to_radians().sin_cos();
    let cx = f64::from(el.x) + f64::from(el.w) / 2.0;
    let cy = f64::from(el.y) + f64::from(el.h) / 2.0;
    let e = cx - cos * cx + sin * cy + cos * tx - sin * ty;
    let f = cy - sin * cx - cos * cy + sin * tx + cos * ty;
    Matrix {
        a: cos as f32,
        b: sin as f32,
        c: -sin as f32,
        d: cos as f32,
        e: e as f32,
        f: f as f32,
    }
}

fn box_of(el: &Element) -> Rect {
    Rect {
        x: el.x as f32,
        y: el.y as f32,
        w: el.w as f32,
        h: el.h as f32,
    }
}

fn rgb(s: &str, id: &str) -> Result<Rgb, SceneError> {
    s.strip_prefix('#')
        .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|h| u32::from_str_radix(h, 16).ok())
        .map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8])
        .ok_or_else(|| SceneError::BadColor { id: id.to_owned() })
}

/// svg.ts shapeNode 와 같은 도형: line = 상자 세로 중앙의 가로선, path = 상자 기준 좌표.
fn shape(el: &Element, s: &ShapeProps) -> Result<Draw, SceneError> {
    let fill = s.fill.as_deref().map(|c| rgb(c, &el.id)).transpose()?;
    let stroke = match &s.stroke {
        Some(st) if st.width > 0 => Some(Stroke {
            color: rgb(&st.color, &el.id)?,
            width: st.width as f32,
        }),
        _ => None,
    };
    let paint = Paint { fill, stroke };
    let b = box_of(el);
    Ok(match &s.geom {
        Geom::Rect { radius } => Draw::Rect {
            rect: b,
            rx: (*radius as f32).min(b.w / 2.0),
            ry: (*radius as f32).min(b.h / 2.0),
            paint,
        },
        Geom::Ellipse => Draw::Ellipse {
            cx: b.x + b.w / 2.0,
            cy: b.y + b.h / 2.0,
            rx: b.w / 2.0,
            ry: b.h / 2.0,
            paint,
        },
        Geom::Line => Draw::Line {
            x1: b.x,
            y1: b.y + b.h / 2.0,
            x2: b.x + b.w,
            y2: b.y + b.h / 2.0,
            paint,
        },
        Geom::Path { d } => Draw::Path {
            segs: path_d::parse(d).map_err(|err| SceneError::BadPath {
                id: el.id.clone(),
                err,
            })?,
            paint,
        },
    })
}

/// svg.ts textLines 와 같은 자리: 줄 시작 x = 요소 x + 줄 x, 기준선 = 요소 y + 줄 기준선.
/// 런은 앞 런의 진행폭만큼 이어 놓는다.
fn glyph_runs(el: &Element, t: &TextProps, layout: &TextLayout) -> Result<Vec<Draw>, SceneError> {
    let mismatch = || SceneError::LayoutMismatch { id: el.id.clone() };
    let color = rgb(&t.color, &el.id)?;
    let mut out = Vec::new();
    for line in &layout.lines {
        let baseline = el.y as f32 + line.baseline_y;
        let mut pen = el.x as f32 + line.x;
        for run in &line.runs {
            let start = run.text_range.start;
            let text = t.text.get(run.text_range.clone()).ok_or_else(mismatch)?;
            let mut glyphs = Vec::with_capacity(run.glyphs.len());
            for g in &run.glyphs {
                glyphs.push(PlacedGlyph {
                    id: g.id,
                    cluster: g.cluster.checked_sub(start).ok_or_else(mismatch)?,
                    x: pen + g.x_offset,
                    y: baseline - g.y_offset,
                });
                pen += g.x_advance;
            }
            out.push(Draw::Glyphs(GlyphRun {
                font: run.font.clone(),
                size: t.size as f32,
                color,
                text: text.to_owned(),
                glyphs,
            }));
        }
    }
    Ok(out)
}
