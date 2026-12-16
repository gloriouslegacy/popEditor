//! [`Raster`] 영역 → PNG·JPG 바이트(render.md R4). 띠(`ROWS` 행)씩 그려 바로 쓰고 버린다 —
//! 출력 전체 픽셀을 한 번에 잡지 않는다(16384² 도 띠 몇 개 분량의 메모리).

use std::cell::RefCell;
use std::fmt;
use std::io::{self, Write};
use std::iter;

use jpeg_encoder::{rgb_to_ycbcr, ImageBuffer, JfifWrite, JpegColorType, PixelDensity};
use png::{BitDepth, PixelDimensions, SrgbRenderingIntent, Unit};

use crate::image_src::Rgba;
use crate::raster::{Raster, RasterError, Region};

/// 띠 높이. raster 의 내부 띠(256행)와 같아야 영역 하나가 내부 띠 하나만 그린다.
const ROWS: u32 = 256;

#[derive(Debug)]
pub enum EncodeError {
    /// 영역이 비었거나 출력 밖, 형식이 담을 수 없는 크기, 또는 그리기 실패.
    Raster(RasterError),
    /// 쓰기 대상이 Err 를 돌려줬다.
    Io(io::Error),
    Png(png::EncodingError),
    Jpeg(jpeg_encoder::EncodingError),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Raster(e) => write!(f, "encode draw failed: {e}"),
            Self::Io(e) => write!(f, "encode write failed: {e}"),
            Self::Png(e) => write!(f, "png encode failed: {e}"),
            Self::Jpeg(e) => write!(f, "jpg encode failed: {e}"),
        }
    }
}

impl std::error::Error for EncodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Raster(e) => Some(e),
            Self::Io(e) => Some(e),
            Self::Png(e) => Some(e),
            Self::Jpeg(e) => Some(e),
        }
    }
}

impl From<RasterError> for EncodeError {
    fn from(e: RasterError) -> Self {
        Self::Raster(e)
    }
}

impl From<io::Error> for EncodeError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<png::EncodingError> for EncodeError {
    fn from(e: png::EncodingError) -> Self {
        match e {
            png::EncodingError::IoError(e) => Self::Io(e),
            e => Self::Png(e),
        }
    }
}

/// `area` 를 RGBA 8비트 PNG 로 흘려 쓴다. sRGB 청크 + DPI 를 pHYs(미터당 px)로.
pub fn png(
    raster: &Raster<'_>,
    area: Region,
    dpi: u16,
    out: &mut dyn Write,
) -> Result<(), EncodeError> {
    let bottom = bottom(area)?;
    let mut enc = png::Encoder::new(out, area.w, area.h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(BitDepth::Eight);
    enc.set_source_srgb(SrgbRenderingIntent::Perceptual);
    let ppm = (u32::from(dpi) * 10_000 + 127) / 254;
    enc.set_pixel_dims(Some(PixelDimensions {
        xppu: ppm,
        yppu: ppm,
        unit: Unit::Meter,
    }));
    let mut writer = enc.write_header()?;
    let mut stream = writer.stream_writer()?;
    let mut y = area.y;
    while y < bottom {
        let band = band(raster, area, bottom, y)?;
        stream.write_all(&band.px.pixels)?;
        y = band.end();
    }
    stream.finish()?;
    // IEND 쓰기 오류는 drop 이 삼키므로 직접 마친다.
    writer.finish()?;
    Ok(())
}

/// `area` 를 baseline JPG(YCbCr)로 흘려 쓴다. 알파는 흰 배경에 합성, DPI 는 JFIF 밀도(인치당).
/// 허프만 최적화·progressive 는 이미지 전체를 잡으므로 쓰지 않는다. 한 변이 65535 를 넘으면 BadSize.
pub fn jpg(
    raster: &Raster<'_>,
    area: Region,
    dpi: u16,
    quality: u8,
    out: &mut dyn Write,
) -> Result<(), EncodeError> {
    let bottom = bottom(area)?;
    let side = |v: u32| {
        u16::try_from(v).map_err(|_| RasterError::BadSize {
            width: area.w,
            height: area.h,
        })
    };
    let src = JpgSrc {
        raster,
        area,
        bottom,
        size: (side(area.w)?, side(area.h)?),
        band: RefCell::new(Ok(band(raster, area, bottom, area.y)?)),
    };
    let mut sink = Sink { out, err: None };
    let mut enc = jpeg_encoder::Encoder::new(&mut sink, quality);
    enc.set_density(PixelDensity::dpi(dpi));
    let done = enc.encode_image(&src);
    if let Some(e) = sink.err {
        return Err(EncodeError::Io(e));
    }
    src.band.into_inner()?;
    done.map_err(EncodeError::Jpeg)
}

/// 영역 아래 끝(배타). 빈 영역·넘침은 BadRegion.
fn bottom(area: Region) -> Result<u32, RasterError> {
    area.y
        .checked_add(area.h)
        .filter(|_| area.w > 0 && area.h > 0)
        .ok_or(RasterError::BadRegion(area))
}

/// 출력 행 `y` 부터 다음 `ROWS` 배수(또는 영역 끝)까지의 띠.
fn band(raster: &Raster<'_>, area: Region, bottom: u32, y: u32) -> Result<Band, RasterError> {
    let end = (y / ROWS + 1).saturating_mul(ROWS).min(bottom);
    let px = raster.region(Region {
        y,
        h: end - y,
        ..area
    })?;
    Ok(Band { top: y, px })
}

struct Band {
    top: u32,
    px: Rgba,
}

impl Band {
    fn end(&self) -> u32 {
        self.top + self.px.height
    }

    /// 출력 행 `y` 의 RGBA(이 띠 밖이면 None).
    fn row(&self, y: u32) -> Option<&[u8]> {
        let w = self.px.width as usize * 4;
        let start = (y.checked_sub(self.top)? as usize).checked_mul(w)?;
        self.px.pixels.get(start..start.checked_add(w)?)
    }
}

struct JpgSrc<'r, 'a> {
    raster: &'r Raster<'a>,
    area: Region,
    bottom: u32,
    size: (u16, u16),
    /// 지금 띠 또는 첫 그리기 오류 — `fill_buffers` 는 오류를 못 돌려주므로 끝에 꺼내 본다.
    band: RefCell<Result<Band, RasterError>>,
}

impl ImageBuffer for &JpgSrc<'_, '_> {
    fn get_jpeg_color_type(&self) -> JpegColorType {
        JpegColorType::Ycbcr
    }

    fn width(&self) -> u16 {
        self.size.0
    }

    fn height(&self) -> u16 {
        self.size.1
    }

    /// 인코더는 행을 위에서 아래로 부르고 마지막 블록에서 끝 행을 되풀이한다. 오류 뒤 행은 흰색.
    fn fill_buffers(&self, y: u16, buffers: &mut [Vec<u8>; 4]) {
        let y = self.area.y + u32::from(y);
        let mut state = self.band.borrow_mut();
        if state.as_ref().is_ok_and(|b| b.row(y).is_none()) {
            *state = band(self.raster, self.area, self.bottom, y);
        }
        let row = state.as_ref().ok().and_then(|b| b.row(y)).unwrap_or(&[]);
        let [luma, cb, cr, _] = buffers;
        let pixels = row
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .chain(iter::repeat([255; 4]))
            .take(usize::from(self.size.0));
        for [r, g, b, a] in pixels {
            let (l, u, v) = rgb_to_ycbcr(on_white(r, a), on_white(g, a), on_white(b, a));
            luma.push(l);
            cb.push(u);
            cr.push(v);
        }
    }
}

/// 직선 알파 채널 값 c 를 흰 배경에 합성.
fn on_white(c: u8, a: u8) -> u8 {
    (255 - ((255 - u32::from(c)) * u32::from(a) + 127) / 255) as u8
}

/// `std::io::Write` → `JfifWrite`(jpeg-encoder 의 std 기능을 끈 채). 첫 쓰기 오류를 보관한다.
struct Sink<'w> {
    out: &'w mut dyn Write,
    err: Option<io::Error>,
}

impl JfifWrite for Sink<'_> {
    fn write_all(&mut self, buf: &[u8]) -> Result<(), jpeg_encoder::EncodingError> {
        self.out.write_all(buf).map_err(|e| {
            let msg = e.to_string();
            self.err = Some(e);
            jpeg_encoder::EncodingError::Write(msg)
        })
    }
}
