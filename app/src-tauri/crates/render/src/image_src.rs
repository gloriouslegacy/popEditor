//! 출력용 이미지 원본 읽기(F9 이미지는 원본 해상도, s6-structure §7).
//! PNG·JPEG 는 헤더 크기로 픽셀 상한을 먼저 보고 RGBA8(직선 알파)로 디코드하며, JPEG 는 EXIF 방향을
//! 픽셀에 적용한다(화면 `<img>` 와 같은 방향). SVG 는 저장본도 `svg_clean` 으로 다시 정리한 결과만
//! usvg 트리로 읽는다. 파일 경로 href 는 읽지 않고, data 이미지는 PNG·JPEG 만 열며(중첩 SVG·gzip
//! 폭탄 차단), fontdb 에는 호출부가 넘긴 글꼴 바이트만 싣는다(std::fs·시스템 폰트 없음, F9).

use std::fmt;
use std::io::Cursor;
use std::sync::Arc;

use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::exif;
use crate::svg_clean::{svg_clean, SvgError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrcKind {
    Png,
    Jpeg,
    Svg,
}

/// 가로·세로는 0 이 아니고 `pixels.len() == width * height * 4` 다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[derive(Debug)]
pub enum ImageSrc {
    Raster(Rgba),
    Svg(Box<usvg::Tree>),
}

/// 앱 크레이트가 E_FILE_SIZE(TooManyPixels)·E_FILE_BROKEN(그 밖)으로 매핑한다.
#[derive(Debug)]
pub enum SrcError {
    TooManyPixels {
        width: u32,
        height: u32,
        max_pixels: u64,
    },
    Malformed(&'static str),
    Png(png::DecodingError),
    Jpeg(zune_jpeg::errors::DecodeErrors),
    Clean(SvgError),
    Svg(usvg::Error),
}

impl fmt::Display for SrcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyPixels {
                width,
                height,
                max_pixels,
            } => write!(
                f,
                "image has too many pixels width={width} height={height} max={max_pixels}"
            ),
            Self::Malformed(why) => write!(f, "image is malformed: {why}"),
            Self::Png(e) => write!(f, "png decode failed: {e}"),
            Self::Jpeg(e) => write!(f, "jpeg decode failed: {e}"),
            Self::Clean(e) => write!(f, "svg clean failed: {e}"),
            Self::Svg(e) => write!(f, "svg parse failed: {e}"),
        }
    }
}

impl std::error::Error for SrcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Png(e) => Some(e),
            Self::Jpeg(e) => Some(e),
            Self::Clean(e) => Some(e),
            Self::Svg(e) => Some(e),
            _ => None,
        }
    }
}

/// 헤더의 가로×세로가 0 이거나 `max_pixels` 를 넘으면 디코드 전에 거부한다(SVG 는 픽셀이 없어 상한 밖).
/// `fonts` 는 SVG 글자에만 쓰는 내장 글꼴 바이트이고, 첫 글꼴의 패밀리가 기본·일반 패밀리가 된다.
/// 함께 돌려주는 bool 은 정리된 SVG 에 `<text>` 가 있었는지다 — 글꼴이 없어 트리에서 빠졌어도 참,
/// PNG·JPEG 는 거짓(W_SVG_TEXT_FONT).
pub fn decode(
    bytes: &[u8],
    kind: SrcKind,
    max_pixels: u64,
    fonts: &[&'static [u8]],
) -> Result<(ImageSrc, bool), SrcError> {
    let raster = |img| (ImageSrc::Raster(img), false);
    match kind {
        SrcKind::Png => decode_png(bytes, max_pixels).map(raster),
        SrcKind::Jpeg => decode_jpeg(bytes, max_pixels).map(raster),
        SrcKind::Svg => parse_svg(bytes, fonts),
    }
}

fn decode_png(bytes: &[u8], max_pixels: u64) -> Result<Rgba, SrcError> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let info = decoder.read_header_info().map_err(SrcError::Png)?;
    let (w, h) = (info.width, info.height);
    check_pixels(w, h, max_pixels)?;
    let mut reader = decoder.read_info().map_err(SrcError::Png)?;
    let size = reader
        .output_buffer_size()
        .ok_or(SrcError::Malformed("png output size overflows"))?;
    let mut buf = vec![0; size];
    let frame = reader.next_frame(&mut buf).map_err(SrcError::Png)?;
    if (frame.width, frame.height) != (w, h) {
        return Err(SrcError::Malformed(
            "png first frame size differs from header",
        ));
    }
    let ch = frame.color_type.samples();
    buf.truncate(frame.buffer_size());
    check_len(buf.len(), (w, h), ch)?;
    let pixels = if ch == 4 { buf } else { to_rgba(&buf, ch)? };
    Ok(Rgba {
        width: w,
        height: h,
        pixels,
    })
}

/// `normalize_to_color8` 뒤 채널은 1(회색)·2(회색+알파)·3(RGB)·4(RGBA) 중 하나다.
fn to_rgba(px: &[u8], ch: usize) -> Result<Vec<u8>, SrcError> {
    px.chunks_exact(ch)
        .map(|p| match *p {
            [g] => Ok([g, g, g, 255]),
            [g, a] => Ok([g, g, g, a]),
            [r, g, b] => Ok([r, g, b, 255]),
            _ => Err(SrcError::Malformed("png channel count unsupported")),
        })
        .collect::<Result<Vec<[u8; 4]>, _>>()
        .map(Vec::into_flattened)
}

fn decode_jpeg(bytes: &[u8], max_pixels: u64) -> Result<Rgba, SrcError> {
    let max_side = usize::from(u16::MAX);
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(max_side)
        .set_max_height(max_side);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    decoder.decode_headers().map_err(SrcError::Jpeg)?;
    let info = decoder
        .info()
        .ok_or(SrcError::Malformed("jpeg info missing after headers"))?;
    let (w, h) = (u32::from(info.width), u32::from(info.height));
    check_pixels(w, h, max_pixels)?;
    let orientation = decoder.exif().map_or(1, |tiff| exif::orientation(tiff));
    let pixels = decoder.decode().map_err(SrcError::Jpeg)?;
    check_len(pixels.len(), (w, h), 4)?;
    let (pixels, width, height) = exif::orient(pixels, (w, h), 4, orientation);
    Ok(Rgba {
        width,
        height,
        pixels,
    })
}

fn parse_svg(bytes: &[u8], fonts: &[&'static [u8]]) -> Result<(ImageSrc, bool), SrcError> {
    let clean = svg_clean(bytes).map_err(SrcError::Clean)?;
    let text = std::str::from_utf8(&clean).map_err(|_| SrcError::Svg(usvg::Error::NotAnUtf8Str))?;
    // usvg::Tree::from_str 와 같은 파싱 옵션 — 한 번 파싱해 글자 여부를 보고 그대로 트리로 바꾼다.
    let xml_opt = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(text, xml_opt)
        .map_err(|e| SrcError::Svg(usvg::Error::ParsingFailed(e)))?;
    // defs 안 글자도 참 — 의도(명세 F9 "글자 든 SVG").
    let has_text = doc
        .descendants()
        .any(|n| n.has_tag_name(("http://www.w3.org/2000/svg", "text")));
    let mut options = usvg::Options::default();
    load_fonts(&mut options, fonts);
    options.image_href_resolver = usvg::ImageHrefResolver {
        resolve_data: Box::new(|mime, data, _| match mime {
            "image/png" => Some(usvg::ImageKind::PNG(data)),
            "image/jpeg" | "image/jpg" => Some(usvg::ImageKind::JPEG(data)),
            _ => None,
        }),
        resolve_string: Box::new(|_, _| None),
    };
    let tree = usvg::Tree::from_xmltree(&doc, &options).map_err(SrcError::Svg)?;
    Ok((ImageSrc::Svg(Box::new(tree)), has_text))
}

fn load_fonts(options: &mut usvg::Options<'_>, fonts: &[&'static [u8]]) {
    let mut db = usvg::fontdb::Database::new();
    let ids: Vec<_> = fonts
        .iter()
        .flat_map(|&data| db.load_font_source(usvg::fontdb::Source::Binary(Arc::new(data))))
        .collect();
    let default = ids
        .first()
        .and_then(|&id| db.face(id))
        .and_then(|face| face.families.first())
        .map(|(name, _)| name.clone());
    if let Some(name) = default {
        // 이름 없는·모르는 패밀리는 usvg 가 serif 로 떨어지므로 일반 패밀리 다섯을 모두 기본 글꼴로 둔다.
        db.set_sans_serif_family(name.as_str());
        db.set_serif_family(name.as_str());
        db.set_monospace_family(name.as_str());
        db.set_cursive_family(name.as_str());
        db.set_fantasy_family(name.as_str());
        options.font_family = name;
    }
    options.fontdb = Arc::new(db);
}

fn check_pixels(width: u32, height: u32, max_pixels: u64) -> Result<(), SrcError> {
    if width == 0 || height == 0 {
        return Err(SrcError::Malformed("image has zero size"));
    }
    if u64::from(width) * u64::from(height) > max_pixels {
        return Err(SrcError::TooManyPixels {
            width,
            height,
            max_pixels,
        });
    }
    Ok(())
}

/// 디코드한 픽셀 바이트 수가 헤더의 가로×세로×채널과 같아야 한다(인덱스 접근 전 검사).
fn check_len(len: usize, (w, h): (u32, u32), ch: usize) -> Result<(), SrcError> {
    let want = (w as usize)
        .checked_mul(h as usize)
        .and_then(|n| n.checked_mul(ch));
    if want != Some(len) {
        return Err(SrcError::Malformed("decoded size differs from header"));
    }
    Ok(())
}
