//! encode: PNG 디코드 = `Raster::region` 픽셀 그대로·sRGB·pHYs·1080×1920(T9.1), 띠 경계를 걸친 영역,
//! JPG 크기·대략 색·JFIF 밀도·흰 배경 합성·품질 50/100, 쓰기 오류 전달, 잘못된 영역.

use std::collections::HashMap;
use std::io::{self, Cursor, Write};

use popeditor_core::Fit;
use popeditor_render::encode::{self, EncodeError};
use popeditor_render::image_src::{ImageSrc, Rgba};
use popeditor_render::raster::{Raster, RasterError, Region};
use popeditor_render::scene::{Draw, Item, Matrix, Paint, Rect, Scene};
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

const MAX: u32 = 16384;
const RED: [u8; 3] = [200, 30, 60];
const BLUE: [u8; 3] = [20, 120, 240];

fn item(draw: Draw) -> Item {
    Item {
        matrix: Matrix::IDENTITY,
        draw,
    }
}

fn fill(color: [u8; 3]) -> Paint {
    Paint {
        fill: Some(color),
        stroke: None,
    }
}

/// 1080×1920: 위 절반 빨강 사각형, 가운데 파랑 원, 나머지는 투명.
fn poster() -> Scene {
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 1080.0,
        h: 960.0,
    };
    Scene {
        width: 1080,
        height: 1920,
        items: vec![
            item(Draw::Rect {
                rect,
                rx: 0.0,
                ry: 0.0,
                paint: fill(RED),
            }),
            item(Draw::Ellipse {
                cx: 540.0,
                cy: 960.0,
                rx: 300.0,
                ry: 300.0,
                paint: fill(BLUE),
            }),
        ],
    }
}

fn full(w: u32, h: u32) -> Region {
    Region { x: 0, y: 0, w, h }
}

fn png_bytes(r: &Raster, area: Region, dpi: u16) -> Vec<u8> {
    let mut out = Vec::new();
    encode::png(r, area, dpi, &mut out).unwrap();
    out
}

fn jpg_bytes(r: &Raster, area: Region, quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    encode::jpg(r, area, 72, quality, &mut out).unwrap();
    out
}

fn decode_png(bytes: &[u8]) -> (png::Info<'static>, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut buf).unwrap();
    (reader.info().clone(), buf)
}

/// (폭, 높이, RGB 픽셀)
fn decode_jpg(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut d = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    let px = d.decode().unwrap();
    let (w, h) = d.dimensions().unwrap();
    (w, h, px)
}

fn rgb_at(px: &[u8], w: usize, x: usize, y: usize) -> [u8; 3] {
    let i = (y * w + x) * 3;
    [px[i], px[i + 1], px[i + 2]]
}

fn assert_near(got: [u8; 3], want: [u8; 3], tol: u8, at: &str) {
    let ok = got.iter().zip(want).all(|(&g, w)| g.abs_diff(w) <= tol);
    assert!(ok, "{at}: got {got:?} want {want:?} ±{tol}");
}

#[test]
fn png_is_region_pixels_with_srgb_and_phys() {
    let scene = poster();
    let images = HashMap::new();
    let r = Raster::new(&scene, &[], &images, 1080, 1920, MAX).unwrap();
    let (info, px) = decode_png(&png_bytes(&r, full(1080, 1920), 300));
    assert_eq!((info.width, info.height), (1080, 1920));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    assert_eq!(info.srgb, Some(png::SrgbRenderingIntent::Perceptual));
    let dims = info.pixel_dims.unwrap();
    assert_eq!(
        (dims.xppu, dims.yppu, dims.unit),
        (11811, 11811, png::Unit::Meter)
    );
    assert!(px == r.region(full(1080, 1920)).unwrap().pixels);
}

/// 띠(256행) 경계에 맞지 않는 영역(타일)도 그 영역 그림 그대로. 72 DPI → 2835 px/m.
#[test]
fn png_unaligned_region_matches() {
    let scene = poster();
    let images = HashMap::new();
    let r = Raster::new(&scene, &[], &images, 1080, 1920, MAX).unwrap();
    let area = Region {
        x: 101,
        y: 300,
        w: 517,
        h: 700,
    };
    let (info, px) = decode_png(&png_bytes(&r, area, 72));
    assert_eq!((info.width, info.height), (517, 700));
    assert_eq!(info.pixel_dims.unwrap().xppu, 2835);
    assert!(px == r.region(area).unwrap().pixels);
}

#[test]
fn jpg_size_colors_and_density() {
    let scene = poster();
    let images = HashMap::new();
    let r = Raster::new(&scene, &[], &images, 1080, 1920, MAX).unwrap();
    let mut bytes = Vec::new();
    encode::jpg(&r, full(1080, 1920), 300, 90, &mut bytes).unwrap();
    // APP0 JFIF: 단위 1(인치), X·Y 밀도 300.
    assert_eq!(&bytes[6..11], b"JFIF\0");
    assert_eq!(&bytes[13..18], &[1, 1, 44, 1, 44]);
    let (w, h, px) = decode_jpg(&bytes);
    assert_eq!((w, h), (1080, 1920));
    assert_near(rgb_at(&px, w, 100, 100), RED, 8, "rect");
    assert_near(rgb_at(&px, w, 540, 1000), BLUE, 8, "circle");
    assert_near(
        rgb_at(&px, w, 100, 1800),
        [255; 3],
        8,
        "transparent → white",
    );
}

/// 품질 경계 50·100: 둘 다 같은 크기·대략 같은 색, 100 이 더 큰 파일.
#[test]
fn jpg_quality_bounds() {
    let scene = poster();
    let images = HashMap::new();
    let r = Raster::new(&scene, &[], &images, 540, 960, MAX).unwrap();
    let low = jpg_bytes(&r, full(540, 960), 50);
    let high = jpg_bytes(&r, full(540, 960), 100);
    assert!(
        high.len() > low.len(),
        "q100 {} q50 {}",
        high.len(),
        low.len()
    );
    for (bytes, tol) in [(low, 24), (high, 4)] {
        let (w, h, px) = decode_jpg(&bytes);
        assert_eq!((w, h), (540, 960));
        assert_near(rgb_at(&px, w, 50, 50), RED, tol, "rect");
        assert_near(rgb_at(&px, w, 270, 500), BLUE, tol, "circle");
        assert_near(rgb_at(&px, w, 50, 900), [255; 3], tol, "white");
    }
}

/// 반투명(알파 128) 파랑 → 흰 배경 합성 ≈ (127, 127, 255).
#[test]
fn jpg_composites_alpha_on_white() {
    let half_blue = ImageSrc::Raster(Rgba {
        width: 4,
        height: 4,
        pixels: [0, 0, 255, 128].repeat(16),
    });
    let images = HashMap::from([("img".to_owned(), half_blue)]);
    let scene = Scene {
        width: 64,
        height: 64,
        items: vec![item(Draw::Image {
            src: "img".to_owned(),
            rect: Rect {
                x: 0.0,
                y: 0.0,
                w: 64.0,
                h: 64.0,
            },
            fit: Fit::Fill,
        })],
    };
    let r = Raster::new(&scene, &[], &images, 64, 64, MAX).unwrap();
    let (w, _, px) = decode_jpg(&jpg_bytes(&r, full(64, 64), 100));
    assert_near(rgb_at(&px, w, 32, 32), [127, 127, 255], 4, "half alpha");
}

/// `left` 바이트까지 받고 그 뒤로 Err.
struct FailAfter {
    left: usize,
}

impl Write for FailAfter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("disk full"));
        }
        let n = buf.len().min(self.left);
        self.left -= n;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn write_errors_are_returned() {
    let scene = poster();
    let images = HashMap::new();
    let r = Raster::new(&scene, &[], &images, 540, 960, MAX).unwrap();
    for left in [0, 100, 5000] {
        let png = encode::png(&r, full(540, 960), 72, &mut FailAfter { left });
        assert!(
            matches!(png, Err(EncodeError::Io(_))),
            "png left={left} {png:?}"
        );
        let jpg = encode::jpg(&r, full(540, 960), 72, 90, &mut FailAfter { left });
        assert!(
            matches!(jpg, Err(EncodeError::Io(_))),
            "jpg left={left} {jpg:?}"
        );
    }
}

#[test]
fn bad_regions_are_rejected() {
    let scene = poster();
    let images = HashMap::new();
    let r = Raster::new(&scene, &[], &images, 540, 960, MAX).unwrap();
    let outside = Region {
        x: 0,
        y: 900,
        w: 540,
        h: 100,
    };
    let empty = Region { h: 0, ..outside };
    let overflow = Region {
        y: u32::MAX,
        ..outside
    };
    for area in [outside, empty, overflow] {
        let png = encode::png(&r, area, 72, &mut Vec::new());
        assert!(
            matches!(png, Err(EncodeError::Raster(RasterError::BadRegion(_)))),
            "png {area:?} {png:?}"
        );
        let mut out = Vec::new();
        let jpg = encode::jpg(&r, area, 72, 90, &mut out);
        assert!(
            matches!(jpg, Err(EncodeError::Raster(RasterError::BadRegion(_)))),
            "jpg {area:?} {jpg:?}"
        );
        assert!(out.is_empty(), "jpg wrote before region check {area:?}");
    }
}
