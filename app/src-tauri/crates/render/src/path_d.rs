//! 도형 path 의 `d`(SVG Path Data) → 절대 좌표 선분. svgtypes 가 상대 좌표·H·V·부드러운 곡선을
//! 풀고 호를 3차 곡선으로 바꾼다. 브라우저는 오류 앞부분까지 그리지만 출력은 오류면 거부한다.

use std::fmt;
use svgtypes::{SimplePathSegment as S, SimplifyingPathParser};

/// 절대 좌표 선분(요소 상자 기준 px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSeg {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathError {
    /// 문법 오류(svgtypes 메시지, 글자 위치 포함).
    Syntax(String),
    /// 좌표가 f32 유한수 범위 밖.
    OutOfRange,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(msg) => write!(f, "path d syntax: {msg}"),
            Self::OutOfRange => f.write_str("path d coordinate out of range"),
        }
    }
}

impl std::error::Error for PathError {}

fn pt(x: f64, y: f64) -> Result<(f32, f32), PathError> {
    let (x, y) = (x as f32, y as f32);
    if x.is_finite() && y.is_finite() {
        Ok((x, y))
    } else {
        Err(PathError::OutOfRange)
    }
}

pub(crate) fn parse(d: &str) -> Result<Vec<PathSeg>, PathError> {
    SimplifyingPathParser::from(d)
        .map(|seg| {
            Ok(match seg.map_err(|e| PathError::Syntax(e.to_string()))? {
                S::MoveTo { x, y } => {
                    let (x, y) = pt(x, y)?;
                    PathSeg::MoveTo(x, y)
                }
                S::LineTo { x, y } => {
                    let (x, y) = pt(x, y)?;
                    PathSeg::LineTo(x, y)
                }
                S::Quadratic { x1, y1, x, y } => {
                    let ((x1, y1), (x, y)) = (pt(x1, y1)?, pt(x, y)?);
                    PathSeg::QuadTo(x1, y1, x, y)
                }
                S::CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    let ((x1, y1), (x2, y2), (x, y)) = (pt(x1, y1)?, pt(x2, y2)?, pt(x, y)?);
                    PathSeg::CubicTo(x1, y1, x2, y2, x, y)
                }
                S::ClosePath => PathSeg::Close,
            })
        })
        .collect()
}
