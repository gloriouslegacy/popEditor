//! AI 로 보낼 첨부 이미지 사본을 긴 변 `max_edge` 로 줄인다(F12, s55-structure V-8).
//! 입력 바이트는 읽기만 하고, 줄일 필요가 없고 JPEG 방향이 1 이며 메타데이터(exif.rs 목록)가
//! 없을 때만 같은 바이트를 그대로 돌려준다. 그 밖에는 다시 인코드해 메타데이터를 뺀다.
//! JPEG 는 EXIF 방향을 픽셀에 적용하고, 다시 인코드한 사본에는 EXIF·ICC 를 넣지 않는다.

use std::fmt;
use std::io::Cursor;

use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::exif;

const JPEG_QUALITY: u8 = 85;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
}

/// 앱 크레이트가 E_FILE_SIZE(TooManyPixels)·E_FILE_BROKEN(그 밖)으로 매핑한다.
#[derive(Debug)]
pub enum FitError {
    TooManyPixels {
        width: u32,
        height: u32,
        max_pixels: u64,
    },
    /// 디코드 결과가 헤더 크기와 다르다(APNG 의 작은 첫 프레임 등).
    Malformed(&'static str),
    Png(png::DecodingError),
    Jpeg(zune_jpeg::errors::DecodeErrors),
    Encode(Box<dyn std::error::Error + Send + Sync>),
}

impl fmt::Display for FitError {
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
            Self::Encode(e) => write!(f, "image encode failed: {e}"),
        }
    }
}

impl std::error::Error for FitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Png(e) => Some(e),
            Self::Jpeg(e) => Some(e),
            Self::Encode(e) => Some(e.as_ref()),
            _ => None,
        }
    }
}

fn encode_err(e: impl std::error::Error + Send + Sync + 'static) -> FitError {
    FitError::Encode(Box::new(e))
}

/// 긴 변이 `max_edge` 를 넘으면 같은 형식으로 줄인 사본을, 메타데이터만 있으면 같은 크기 사본을,
/// 둘 다 아니면 원본 바이트를 돌려준다.
/// 헤더의 가로×세로가 `max_pixels` 를 넘으면 디코드 전에 거부한다.
pub fn image_fit(
    bytes: &[u8],
    kind: ImageKind,
    max_edge: u32,
    max_pixels: u64,
) -> Result<(Vec<u8>, ImageKind), FitError> {
    let fitted = match kind {
        ImageKind::Png => fit_png(bytes, max_edge, max_pixels)?,
        ImageKind::Jpeg => fit_jpeg(bytes, max_edge, max_pixels)?,
    };
    Ok((fitted.unwrap_or_else(|| bytes.to_vec()), kind))
}

fn fit_png(bytes: &[u8], max_edge: u32, max_pixels: u64) -> Result<Option<Vec<u8>>, FitError> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let info = decoder.read_header_info().map_err(FitError::Png)?;
    let (w, h) = (info.width, info.height);
    check_pixels(w, h, max_pixels)?;
    let target_size = target(w, h, max_edge);
    if target_size.is_none() && !exif::png_has_metadata(bytes) {
        return Ok(None);
    }
    let mut reader = decoder.read_info().map_err(FitError::Png)?;
    let size = reader
        .output_buffer_size()
        .ok_or(FitError::Malformed("png output size overflows"))?;
    let mut buf = vec![0; size];
    let frame = reader.next_frame(&mut buf).map_err(FitError::Png)?;
    let ch = frame.color_type.samples();
    if (frame.width, frame.height) != (w, h) {
        return Err(FitError::Malformed(
            "png first frame size differs from header",
        ));
    }
    let pixels = buf
        .get(..frame.buffer_size())
        .ok_or(FitError::Malformed("png frame exceeds buffer"))?;
    check_len(pixels.len(), (w, h), ch)?;
    let small = target_size.map(|t| shrink(pixels, (w, h), t, ch));
    let (tw, th) = target_size.unwrap_or((w, h));

    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, tw, th);
    encoder.set_color(frame.color_type);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(encode_err)?;
    writer
        .write_image_data(small.as_deref().unwrap_or(pixels))
        .map_err(encode_err)?;
    writer.finish().map_err(encode_err)?;
    Ok(Some(out))
}

/// CMYK·YCCK·그레이 입력도 디코더가 RGB 로 바꿔 내므로 사본은 늘 RGB 다.
fn fit_jpeg(bytes: &[u8], max_edge: u32, max_pixels: u64) -> Result<Option<Vec<u8>>, FitError> {
    let max_side = usize::from(u16::MAX);
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGB)
        .set_max_width(max_side)
        .set_max_height(max_side);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    decoder.decode_headers().map_err(FitError::Jpeg)?;
    let info = decoder
        .info()
        .ok_or(FitError::Malformed("jpeg info missing after headers"))?;
    let (w, h) = (u32::from(info.width), u32::from(info.height));
    check_pixels(w, h, max_pixels)?;
    let orientation = decoder.exif().map_or(1, |tiff| exif::orientation(tiff));
    let size = target(w, h, max_edge);
    if size.is_none() && orientation == 1 && !exif::jpeg_has_metadata(bytes) {
        return Ok(None);
    }
    let pixels = decoder.decode().map_err(FitError::Jpeg)?;
    check_len(pixels.len(), (w, h), 3)?;
    let pixels = match size {
        Some(t) => shrink(&pixels, (w, h), t, 3),
        None => pixels,
    };
    let (pixels, ow, oh) = exif::orient(pixels, size.unwrap_or((w, h)), 3, orientation);

    let mut out = Vec::new();
    // JPEG 의 가로·세로는 u16 이고 줄이거나 돌린 크기는 원본의 두 변 안이라 잘리지 않는다.
    jpeg_encoder::Encoder::new(&mut out, JPEG_QUALITY)
        .encode(&pixels, ow as u16, oh as u16, jpeg_encoder::ColorType::Rgb)
        .map_err(encode_err)?;
    Ok(Some(out))
}

fn check_pixels(width: u32, height: u32, max_pixels: u64) -> Result<(), FitError> {
    if u64::from(width) * u64::from(height) > max_pixels {
        return Err(FitError::TooManyPixels {
            width,
            height,
            max_pixels,
        });
    }
    Ok(())
}

/// 디코드한 픽셀 바이트 수가 헤더의 가로×세로×채널과 같아야 한다(인덱스 접근 전 검사).
fn check_len(len: usize, (w, h): (u32, u32), ch: usize) -> Result<(), FitError> {
    let want = (w as usize)
        .checked_mul(h as usize)
        .and_then(|n| n.checked_mul(ch));
    if want != Some(len) {
        return Err(FitError::Malformed("decoded size differs from header"));
    }
    Ok(())
}

/// 긴 변을 `max_edge` 로 맞춘 크기(비율 유지·반올림·최소 1). 줄일 필요가 없으면 None.
fn target(w: u32, h: u32, max_edge: u32) -> Option<(u32, u32)> {
    let long = u64::from(w.max(h));
    if long <= u64::from(max_edge) {
        return None;
    }
    let scale = |v: u32| ((u64::from(v) * u64::from(max_edge) + long / 2) / long).max(1) as u32;
    Some((scale(w), scale(h)))
}

/// 면적 평균 박스 필터(정수 경계, 감마 무시). 가로를 먼저 줄인 뒤 세로를 줄인다.
pub(crate) fn shrink(src: &[u8], (w, h): (u32, u32), (tw, th): (u32, u32), ch: usize) -> Vec<u8> {
    let (w, h, tw) = (w as usize, h as usize, tw as usize);
    let xs = spans(w, tw);
    let mut mid = vec![0u8; h * tw * ch];
    for y in 0..h {
        for (tx, &(x0, x1)) in xs.iter().enumerate() {
            for c in 0..ch {
                let sum = (x0..x1).map(|x| u64::from(src[(y * w + x) * ch + c])).sum();
                mid[(y * tw + tx) * ch + c] = average(sum, x1 - x0);
            }
        }
    }
    let row = tw * ch;
    let mut out = vec![0u8; th as usize * row];
    for (ty, &(y0, y1)) in spans(h, th as usize).iter().enumerate() {
        for i in 0..row {
            let sum = (y0..y1).map(|y| u64::from(mid[y * row + i])).sum();
            out[ty * row + i] = average(sum, y1 - y0);
        }
    }
    out
}

/// 원본 칸 `n` 개를 `tn`(≤ n) 개로 묶은 구간 [시작, 끝). 구간마다 1칸 이상이다.
fn spans(n: usize, tn: usize) -> Vec<(usize, usize)> {
    (0..tn).map(|i| (i * n / tn, (i + 1) * n / tn)).collect()
}

fn average(sum: u64, count: usize) -> u8 {
    let count = count as u64;
    ((sum + count / 2) / count) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 정상 JPEG 로는 디코더가 길이를 어긋나게 내지 않아, JPEG 경로가 쓰는 검사를 직접 본다.
    #[test]
    fn decoded_length_must_match_header() {
        assert!(check_len(4 * 3 * 3, (4, 3), 3).is_ok());
        for len in [0, 4 * 3 * 3 - 1, 4 * 3 * 3 + 3] {
            assert!(matches!(
                check_len(len, (4, 3), 3),
                Err(FitError::Malformed(_))
            ));
        }
        assert!(check_len(0, (u32::MAX, u32::MAX), 4).is_err());
    }
}
