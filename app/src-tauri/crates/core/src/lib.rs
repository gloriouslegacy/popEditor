//! popEditor 저장 형식·도메인 규칙(design-format.md F1~F6). tauri·파일·시계·난수에 의존하지 않는다.

pub mod asset_key;
mod design;
pub mod migrate;

pub use design::{
    Align, Canvas, Design, Element, ElementKind, Fit, FontRef, Geom, ImageProps, Role, ShapeProps,
    Stroke, TextProps,
};
