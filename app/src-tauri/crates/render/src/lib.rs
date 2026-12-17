//! popEditor 폰트·SVG 처리와 (단계 4~6) 레이아웃·그리기(render.md R1~R5).
//! 입력은 바이트·구조체만 — tauri·파일·시스템 폰트·시계에 의존하지 않는다.

pub mod encode;
mod exif;
mod font_info;
pub mod font_scan;
mod glyph;
mod image_fit;
pub mod image_src;
mod layout;
mod layout_chars;
mod path_d;
pub mod pdf;
mod pdf_text;
pub mod raster;
pub mod scene;
mod scene_types;
mod svg_clean;
mod svg_css;
mod svg_limits;
pub mod ttc_face;

pub use font_info::{font_info, Embedding, FontError, FontInfo};
pub use image_fit::{image_fit, FitError, ImageKind};
pub use layout::{
    layout, Align, FontKey, FontSet, Glyph, LayoutError, Line, Run, TextInput, TextLayout,
};
pub use path_d::{PathError, PathSeg};
pub use svg_clean::{svg_clean, SvgError, MAX_SVG_BYTES};
