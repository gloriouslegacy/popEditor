//! popEditor 저장 형식·도메인 규칙(design-format.md F1~F6). tauri·파일·시계·난수에 의존하지 않는다.

pub mod asset_key;
mod design;
pub mod filename;
pub mod migrate;
mod preset;
mod validate;

pub use design::{
    Align, Canvas, Design, Element, ElementKind, Fit, FontRef, Geom, ImageProps, Role, ShapeProps,
    Stroke, TextProps,
};
pub use preset::{
    copy_name, normalize_preset, Brand, ColorSpace, Grid, LogoAnchor, OutputFormat, Preset,
    RequiredTextPlacement, SafeMargin,
};
pub use validate::{
    preset_warnings, validate_file_safe_name, validate_preset, validate_preset_name_unique,
    Invalid, InvalidKind, Warning,
};
