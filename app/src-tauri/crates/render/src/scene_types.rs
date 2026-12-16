//! scene 의 데이터 타입(그릴 항목·행렬·오류). 경로는 `scene::` 로 다시 내보낸다.

use crate::layout::FontKey;
use crate::path_d::{PathError, PathSeg};
use popeditor_core::Fit;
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
    /// 이미지 자리 = 요소 상자. 그린 자리는 [`crate::scene::fit_rect`], cover 는 상자 밖을 자른다.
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
