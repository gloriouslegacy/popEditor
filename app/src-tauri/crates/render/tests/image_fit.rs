//! image_fit: 긴 변 2048 맞춤·작은 이미지 원본 유지·픽셀 상한·깨진 입력·PNG/JPEG 왕복
//! · PNG 색 형식·APNG 첫 프레임 · CMYK JPEG · EXIF 방향 적용과 제거.

use std::io::Cursor;

use popeditor_render::{image_fit, FitError, ImageKind};
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

const EDGE: u32 = 2048;
const MAX_PIXELS: u64 = 40_000_000;
const COLOR: [u8; 3] = [10, 200, 30];

fn make_png(w: u32, h: u32) -> Vec<u8> {
    let pixels: Vec<u8> = (0..w * h)
        .flat_map(|_| [COLOR[0], COLOR[1], COLOR[2], 255])
        .collect();
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    out
}

fn make_jpeg(w: u16, h: u16) -> Vec<u8> {
    let pixels: Vec<u8> = (0..u32::from(w) * u32::from(h))
        .flat_map(|_| COLOR)
        .collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 90)
        .encode(&pixels, w, h, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    out
}

/// 다시 디코드해 (가로, 세로, 가운데 픽셀 RGB) 를 돌려준다.
fn decode_png(bytes: &[u8]) -> (u32, u32, [u8; 3]) {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut buf).unwrap();
    assert_eq!(frame.color_type, png::ColorType::Rgba);
    let at = ((frame.height / 2 * frame.width + frame.width / 2) * 4) as usize;
    (
        frame.width,
        frame.height,
        [buf[at], buf[at + 1], buf[at + 2]],
    )
}

fn decode_jpeg(bytes: &[u8]) -> (u32, u32, [u8; 3]) {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    let pixels = decoder.decode().unwrap();
    let (w, h) = decoder.dimensions().unwrap();
    let at = (h / 2 * w + w / 2) * 3;
    (
        w as u32,
        h as u32,
        [pixels[at], pixels[at + 1], pixels[at + 2]],
    )
}

fn assert_near(got: [u8; 3], tolerance: u8) {
    for (g, e) in got.iter().zip(COLOR) {
        assert!(g.abs_diff(e) <= tolerance, "got={got:?} want={COLOR:?}");
    }
}

#[test]
fn png_long_edge_fits_2048_both_orientations() {
    for ((w, h), want) in [((4096, 1000), (2048, 500)), ((1000, 3000), (683, 2048))] {
        let (out, kind) = image_fit(&make_png(w, h), ImageKind::Png, EDGE, MAX_PIXELS).unwrap();
        assert_eq!(kind, ImageKind::Png);
        let (ow, oh, center) = decode_png(&out);
        assert_eq!((ow, oh), want);
        assert_eq!(center, COLOR);
    }
}

#[test]
fn jpeg_long_edge_fits_2048_both_orientations() {
    for ((w, h), want) in [((3000, 1000), (2048, 683)), ((900, 4096), (450, 2048))] {
        let (out, kind) = image_fit(&make_jpeg(w, h), ImageKind::Jpeg, EDGE, MAX_PIXELS).unwrap();
        assert_eq!(kind, ImageKind::Jpeg);
        let (ow, oh, center) = decode_jpeg(&out);
        assert_eq!((ow, oh), want);
        assert_near(center, 8);
    }
}

#[test]
fn small_images_are_returned_byte_identical() {
    let png = make_png(2048, 700);
    assert_eq!(
        image_fit(&png, ImageKind::Png, EDGE, MAX_PIXELS).unwrap().0,
        png
    );
    let jpeg = make_jpeg(640, 2048);
    assert_eq!(
        image_fit(&jpeg, ImageKind::Jpeg, EDGE, MAX_PIXELS)
            .unwrap()
            .0,
        jpeg
    );
}

#[test]
fn png_header_over_pixel_limit_is_rejected_before_decode() {
    let mut header = Vec::new();
    let encoder = png::Encoder::new(&mut header, 20_000, 20_000);
    drop(encoder.write_header().unwrap());
    let err = image_fit(&header, ImageKind::Png, EDGE, MAX_PIXELS).unwrap_err();
    assert!(
        matches!(
            err,
            FitError::TooManyPixels {
                width: 20_000,
                height: 20_000,
                max_pixels: MAX_PIXELS
            }
        ),
        "{err}"
    );
}

#[test]
fn jpeg_header_over_pixel_limit_is_rejected_before_decode() {
    let mut jpeg = make_jpeg(16, 16);
    let sof = jpeg.windows(2).position(|m| m == [0xFF, 0xC0]).unwrap();
    // SOF0: 마커 2 · 길이 2 · 정밀도 1 · 세로 2 · 가로 2
    jpeg[sof + 5..sof + 9].copy_from_slice(&[0x4E, 0x20, 0x4E, 0x20]);
    let err = image_fit(&jpeg, ImageKind::Jpeg, EDGE, MAX_PIXELS).unwrap_err();
    assert!(
        matches!(
            err,
            FitError::TooManyPixels {
                width: 20_000,
                height: 20_000,
                ..
            }
        ),
        "{err}"
    );
}

#[test]
fn broken_bytes_are_rejected() {
    let garbage = b"not an image at all".as_slice();
    assert!(matches!(
        image_fit(garbage, ImageKind::Png, EDGE, MAX_PIXELS),
        Err(FitError::Png(_))
    ));
    assert!(matches!(
        image_fit(garbage, ImageKind::Jpeg, EDGE, MAX_PIXELS),
        Err(FitError::Jpeg(_))
    ));

    let png = make_png(3000, 3000);
    let truncated = &png[..png.len() / 2];
    assert!(matches!(
        image_fit(truncated, ImageKind::Png, EDGE, MAX_PIXELS),
        Err(FitError::Png(_))
    ));
}

/// 픽셀 하나의 원본 바이트 `pixel` 로 채운 3000×10 PNG. Indexed 면 팔레트 `COLOR` 한 색과 `trns`.
fn make_png_as(
    pixel: &[u8],
    color: png::ColorType,
    depth: png::BitDepth,
    trns: Option<u8>,
) -> Vec<u8> {
    let data = pixel.repeat(3000 * 10);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 3000, 10);
    encoder.set_color(color);
    encoder.set_depth(depth);
    if color == png::ColorType::Indexed {
        encoder.set_palette(COLOR.to_vec());
    }
    if let Some(alpha) = trns {
        encoder.set_trns(vec![alpha]);
    }
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    out
}

/// 다시 디코드해 (가로, 세로, 색 형식, 첫 픽셀 바이트) 를 돌려준다. 깊이는 8 이어야 한다.
fn decode_png_raw(bytes: &[u8]) -> (u32, u32, png::ColorType, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut buf).unwrap();
    assert_eq!(frame.bit_depth, png::BitDepth::Eight);
    let ch = frame.color_type.samples();
    (
        frame.width,
        frame.height,
        frame.color_type,
        buf[..ch].to_vec(),
    )
}

#[test]
fn png_gray_palette_16bit_and_transparent_are_shrunk_to_8bit() {
    use png::BitDepth::{Eight, Sixteen};
    use png::ColorType::{Grayscale, Indexed, Rgb, Rgba};
    let sixteen = [0x12, 0x34, 0xAB, 0xCD, 0x56, 0x78];
    let cases = [
        (
            make_png_as(&[77], Grayscale, Eight, None),
            Grayscale,
            vec![77],
        ),
        (make_png_as(&[0], Indexed, Eight, None), Rgb, COLOR.to_vec()),
        (
            make_png_as(&[0], Indexed, Eight, Some(128)),
            Rgba,
            vec![10, 200, 30, 128],
        ),
        (
            make_png_as(&sixteen, Rgb, Sixteen, None),
            Rgb,
            vec![0x12, 0xAB, 0x56],
        ),
        (
            make_png_as(&[10, 200, 30, 0], Rgba, Eight, None),
            Rgba,
            vec![10, 200, 30, 0],
        ),
    ];
    for (i, (png, want_color, want_pixel)) in cases.into_iter().enumerate() {
        let (out, _) = image_fit(&png, ImageKind::Png, EDGE, MAX_PIXELS).unwrap();
        let (ow, oh, color, pixel) = decode_png_raw(&out);
        assert_eq!(
            (ow, oh, color, pixel),
            (2048, 7, want_color, want_pixel),
            "case={i}"
        );
    }
}

#[test]
fn apng_with_smaller_first_frame_is_rejected_without_panic() {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 3000, 10);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_animated(1, 0).unwrap();
    let mut writer = encoder.write_header().unwrap();
    writer.set_frame_dimension(100, 5).unwrap();
    writer.write_image_data(&[255; 100 * 5 * 4]).unwrap();
    writer.finish().unwrap();
    // png 0.18 은 기본 이미지 fcTL 이 IHDR 과 다르면 먼저 거부한다. 디코더가 놓치면 Malformed 가 받는다.
    let err = image_fit(&out, ImageKind::Png, EDGE, MAX_PIXELS).unwrap_err();
    assert!(
        matches!(err, FitError::Png(_) | FitError::Malformed(_)),
        "{err}"
    );
}

#[test]
fn cmyk_jpeg_is_converted_to_rgb_when_shrunk_and_kept_when_small() {
    let cmyk = |w: u16, h: u16| {
        let pixels = [0u8, 0, 0, 0].repeat(usize::from(w) * usize::from(h));
        let mut out = Vec::new();
        jpeg_encoder::Encoder::new(&mut out, 90)
            .encode(&pixels, w, h, jpeg_encoder::ColorType::Cmyk)
            .unwrap();
        out
    };
    let big = cmyk(3000, 100);
    let mut decoder = JpegDecoder::new(Cursor::new(&big));
    decoder.decode_headers().unwrap();
    assert_eq!(decoder.input_colorspace(), Some(ColorSpace::CMYK));

    let (out, kind) = image_fit(&big, ImageKind::Jpeg, EDGE, MAX_PIXELS).unwrap();
    assert_eq!(kind, ImageKind::Jpeg);
    let (ow, oh, pixels, _) = decode_jpeg_full(&out);
    assert_eq!((ow, oh, pixels.len()), (2048, 68, 2048 * 68 * 3));

    let small = cmyk(100, 100);
    assert_eq!(
        image_fit(&small, ImageKind::Jpeg, EDGE, MAX_PIXELS)
            .unwrap()
            .0,
        small
    );
}

/// 사분면 색 [왼위, 오른위, 왼아래, 오른아래] — 방향 적용 결과를 모서리 색으로 확인한다.
const QUADS: [[u8; 3]; 4] = [[230, 20, 20], [20, 230, 20], [20, 20, 230], [240, 240, 240]];
const GPS_MARK: &[u8] = b"GPS-37.5665N-126.9780E";

fn quadrant_pixels(w: u16, h: u16) -> Vec<u8> {
    let (w, h) = (usize::from(w), usize::from(h));
    (0..w * h)
        .flat_map(|i| QUADS[usize::from(i / w >= h / 2) * 2 + usize::from(i % w >= w / 2)])
        .collect()
}

/// APP1 본문: `Exif\0\0` · TIFF 헤더 · IFD0(방향 한 칸) · 개인정보 흉내 꼬리.
/// 바이트 위치: IFD0 오프셋 10..14 · 칸 수 14..16 · 태그 16..18 · 형식 18..20 · 값 24..26.
fn exif_segment(big: bool, orientation: u16) -> Vec<u8> {
    let b16 = |v: u16| {
        if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let b32 = |v: u32| {
        if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let mut seg = b"Exif\0\0".to_vec();
    seg.extend_from_slice(if big { b"MM\0*" } else { b"II*\0" });
    seg.extend(b32(8));
    seg.extend(b16(1));
    seg.extend(b16(0x0112));
    seg.extend(b16(3));
    seg.extend(b32(1));
    seg.extend(b16(orientation));
    seg.extend([0, 0]);
    seg.extend(b32(0));
    seg.extend_from_slice(GPS_MARK);
    seg
}

fn make_jpeg_with_exif(w: u16, h: u16, app1: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, 95);
    encoder.add_app_segment(1, app1).unwrap();
    encoder
        .encode(&quadrant_pixels(w, h), w, h, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    out
}

/// 다시 디코드해 (가로, 세로, RGB 픽셀, EXIF 유무) 를 돌려준다.
fn decode_jpeg_full(bytes: &[u8]) -> (usize, usize, Vec<u8>, bool) {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    let pixels = decoder.decode().unwrap();
    let (w, h) = decoder.dimensions().unwrap();
    (w, h, pixels, decoder.exif().is_some())
}

/// 네 사분면 가운데 픽셀이 가장 가까운 `QUADS` 번호 [왼위, 오른위, 왼아래, 오른아래].
fn quadrants(pixels: &[u8], w: usize, h: usize) -> [usize; 4] {
    let nearest = |x: usize, y: usize| {
        let p = &pixels[(y * w + x) * 3..][..3];
        let dist = |q: &[u8; 3]| {
            q.iter()
                .zip(p)
                .map(|(a, b)| u32::from(a.abs_diff(*b)))
                .sum::<u32>()
        };
        (0..4).min_by_key(|&i| dist(&QUADS[i])).unwrap()
    };
    let (x0, x1, y0, y1) = (w / 4, w * 3 / 4, h / 4, h * 3 / 4);
    [
        nearest(x0, y0),
        nearest(x1, y0),
        nearest(x0, y1),
        nearest(x1, y1),
    ]
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn jpeg_exif_orientation_is_applied_and_exif_removed() {
    let plain = make_jpeg_with_exif(64, 32, exif_segment(false, 1));
    let (w, h, pixels, _) = decode_jpeg_full(&plain);
    assert_eq!(quadrants(&pixels, w, h), [0, 1, 2, 3]);

    let cases = [
        (false, 3, (64, 32), [3, 2, 1, 0]),
        (true, 6, (32, 64), [2, 0, 3, 1]),
        (false, 8, (32, 64), [1, 3, 0, 2]),
    ];
    for (big, orientation, want_size, want) in cases {
        let src = make_jpeg_with_exif(64, 32, exif_segment(big, orientation));
        assert!(contains(&src, GPS_MARK));
        let (out, kind) = image_fit(&src, ImageKind::Jpeg, EDGE, MAX_PIXELS).unwrap();
        assert_eq!(kind, ImageKind::Jpeg);
        assert!(!contains(&out, b"Exif\0\0") && !contains(&out, GPS_MARK));
        let (w, h, pixels, has_exif) = decode_jpeg_full(&out);
        assert!(!has_exif);
        assert_eq!((w, h), want_size, "orientation={orientation}");
        assert_eq!(quadrants(&pixels, w, h), want, "orientation={orientation}");
    }
}

#[test]
fn large_jpeg_is_shrunk_then_rotated() {
    let src = make_jpeg_with_exif(3000, 1500, exif_segment(false, 6));
    let (out, _) = image_fit(&src, ImageKind::Jpeg, EDGE, MAX_PIXELS).unwrap();
    let (w, h, pixels, has_exif) = decode_jpeg_full(&out);
    assert_eq!((w, h, has_exif), (1024, 2048, false));
    assert_eq!(quadrants(&pixels, w, h), [2, 0, 3, 1]);
}

#[test]
fn broken_exif_is_treated_as_orientation_1() {
    let edit = |patches: &[(usize, &[u8])]| {
        let mut seg = exif_segment(false, 6);
        for &(at, bytes) in patches {
            seg[at..at + bytes.len()].copy_from_slice(bytes);
        }
        seg
    };
    let past_end = (exif_segment(false, 6).len() - 6) as u32;
    let cases = [
        edit(&[(10, &u32::MAX.to_le_bytes())]),
        edit(&[(10, &past_end.to_le_bytes())]),
        edit(&[
            (14, &u16::MAX.to_le_bytes()),
            (16, &0x0100u16.to_le_bytes()),
        ]),
        edit(&[(24, &9u16.to_le_bytes())]),
        edit(&[(18, &4u16.to_le_bytes())]),
        edit(&[(6, b"XX")]),
        exif_segment(false, 6)[..20].to_vec(),
    ];
    for (i, app1) in cases.into_iter().enumerate() {
        let src = make_jpeg_with_exif(64, 32, app1);
        let out = image_fit(&src, ImageKind::Jpeg, EDGE, MAX_PIXELS)
            .unwrap()
            .0;
        assert!(!contains(&out, b"Exif\0\0"), "case={i}");
        let (w, h, pixels, has_exif) = decode_jpeg_full(&out);
        assert_eq!((w, h, has_exif), (64, 32, false), "case={i}");
        assert_eq!(quadrants(&pixels, w, h), [0, 1, 2, 3], "case={i}");
    }
}
