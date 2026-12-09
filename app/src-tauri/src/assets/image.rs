// assets::image: 이미지 첨부 PNG/JPG(매직·헤더 크기)·SVG(정리본·루트 크기) 검사(명세 F5·공통 SVG 정리). 파일 쓰기 없음.

use std::borrow::Cow;

use popeditor_render::{svg_clean, SvgError};

use super::{broken, size_error, type_error, Asset, Importer, MIB};
use crate::error::{AppError, ErrorCode};

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_MAGIC: &[u8] = b"\xFF\xD8\xFF";
/// SVG 엔티티 거부 때 E_FILE_BROKEN params `hint` 로 붙이는 안내 키(카탈로그).
const SVG_RESAVE_HINT: &str = "I_SVG_RESAVE";

/// PNG·JPG·SVG 각 20MB(명세 F5).
pub(super) struct Images;

impl Importer for Images {
    fn exts(&self) -> &'static [&'static str] {
        &["png", "jpg", "jpeg", "svg"]
    }

    // shortcut: limits.json 에 첨부 크기 키가 없어 여기 상수, 키가 생기면 거기서 읽는다.
    fn max_bytes(&self) -> usize {
        20 * MIB
    }

    fn convert<'a>(
        &self,
        name: &str,
        ext: &str,
        bytes: &'a [u8],
    ) -> Result<Option<Asset<'a>>, AppError> {
        match ext {
            "svg" => svg(name, bytes).map(Some),
            "png" => raster(name, bytes, ("png", "image/png", PNG_MAGIC)).map(Some),
            _ => raster(name, bytes, ("jpg", "image/jpeg", JPEG_MAGIC)).map(Some),
        }
    }
}

/// 매직이 확장자와 다르면 E_FILE_TYPE, 헤더 크기를 못 읽거나 0 이면 E_FILE_BROKEN.
fn raster<'a>(
    name: &str,
    bytes: &'a [u8],
    (ext, mime, magic): (&'static str, &'static str, &[u8]),
) -> Result<Asset<'a>, AppError> {
    if !bytes.starts_with(magic) {
        return Err(type_error(name).with_cause("magic mismatch"));
    }
    // shortcut: 헤더의 가로·세로만 확인하고 픽셀 수 상한은 보지 않음, 단계 5 렌더(디코드) 때 상한을 둔다.
    match imagesize::blob_size(bytes) {
        Ok(s) if s.width > 0 && s.height > 0 => Ok(Asset {
            ext,
            mime,
            bytes: Cow::Borrowed(bytes),
            w: u32::try_from(s.width).unwrap_or(u32::MAX),
            h: u32::try_from(s.height).unwrap_or(u32::MAX),
        }),
        other => Err(broken(name).with_cause(format!("header {other:?}"))),
    }
}

/// 정리본(스크립트·이벤트 속성·외부 참조 제거)과 루트 크기. 엔티티 = E_FILE_BROKEN + 안내, 크기를 못 정하면 E_FILE_BROKEN.
fn svg(name: &str, bytes: &[u8]) -> Result<Asset<'static>, AppError> {
    let cleaned = svg_clean(bytes).map_err(|e| svg_error(name, &e))?;
    let Some((w, h)) = svg_size(&cleaned) else {
        return Err(broken(name).with_cause("svg root has no size"));
    };
    let (ext, mime) = ("svg", "image/svg+xml");
    Ok(Asset {
        ext,
        mime,
        bytes: Cow::Owned(cleaned),
        w,
        h,
    })
}

/// SvgError → E_FILE_SIZE(TooLarge) · E_FILE_BROKEN + hint(Entity) · E_FILE_BROKEN(나머지).
fn svg_error(name: &str, e: &SvgError) -> AppError {
    let err = match e {
        SvgError::TooLarge { .. } => size_error(name, Images.max_bytes()),
        SvgError::Entity => AppError::new(
            ErrorCode::FileBroken,
            &[("file", name), ("hint", SVG_RESAVE_HINT)],
        ),
        _ => broken(name),
    };
    err.with_cause(format!("svg {e}"))
}

/// 정리본 루트 `<svg …>` 의 width·height(단위 없음·px), 없거나 다른 단위면 viewBox 의 폭·높이. 올림, 1 이상.
/// 정리본은 svg_clean 이 `이름="값"` 꼴로만 쓴다.
fn svg_size(cleaned: &[u8]) -> Option<(u32, u32)> {
    let text = std::str::from_utf8(cleaned).ok()?;
    let root = &text[..text.find('>')?];
    let attr = |key: &str| {
        let start = root.find(&format!(" {key}=\""))? + key.len() + 3;
        root[start..].split('"').next()
    };
    let px = |v: &str| v.trim().trim_end_matches("px").parse::<f64>().ok();
    let size = match (attr("width").and_then(px), attr("height").and_then(px)) {
        (Some(w), Some(h)) => (w, h),
        _ => {
            let view: Vec<f64> = attr("viewBox")?
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|s| !s.is_empty())
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            (*view.get(2)?, *view.get(3)?)
        }
    };
    let side = |v: f64| (v.is_finite() && v > 0.0).then(|| v.ceil().min(u32::MAX.into()) as u32);
    Some((side(size.0)?, side(size.1)?))
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod tests;
