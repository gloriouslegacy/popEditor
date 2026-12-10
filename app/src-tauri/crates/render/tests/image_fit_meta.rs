//! image_fit: 줄일 필요 없는 작은 이미지라도 허용 목록 밖 마커·청크(JPEG APP1~15·COM·긴 APP0,
//! PNG tEXt·eXIf·tIME·sPLT·비공개)가 있으면 같은 크기로 다시 인코드해 뺀다. 표준 파일은 그대로.

use std::io::Cursor;

use popeditor_render::{image_fit, ImageKind};
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

const EDGE: u32 = 2048;
const MAX_PIXELS: u64 = 40_000_000;
const COLOR: [u8; 3] = [10, 200, 30];
const GPS_MARK: &[u8] = b"GPS-37.5665N-126.9780E";
/// 리틀 엔디언 TIFF 헤더 · IFD0 한 칸(방향 1) · 다음 IFD 없음. 뒤에 GPS 흉내 바이트를 붙여 쓴다.
const TIFF_ORIENTATION_1: &[u8] =
    b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x01\0\0\0\0\0\0\0";

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// 64×32 한 색 JPEG 에 `nr` 번 APP 세그먼트(`head` + GPS 흉내)를 넣는다.
fn jpeg_with_app(nr: u8, head: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, 95);
    encoder
        .add_app_segment(nr, [head, GPS_MARK].concat())
        .unwrap();
    encoder
        .encode(&COLOR.repeat(64 * 32), 64, 32, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    out
}

fn png_with_chunks(chunks: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let pixels = [COLOR[0], COLOR[1], COLOR[2], 255].repeat(64 * 32);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 64, 32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    for &(kind, data) in chunks {
        writer
            .write_chunk(png::chunk::ChunkType(kind), data)
            .unwrap();
    }
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    out
}

#[test]
fn small_jpeg_metadata_segments_are_removed_keeping_size() {
    let exif = [b"Exif\0\0".as_slice(), TIFF_ORIENTATION_1].concat();
    // 인코더가 APP1~15 만 받으므로 APP1 로 넣은 뒤 마커 바이트를 바꾼다.
    let retag = |marker: u8, head: &[u8]| {
        let mut src = jpeg_with_app(1, head);
        let at = src.windows(2).position(|m| m == [0xFF, 0xE1]).unwrap();
        src[at + 1] = marker;
        src
    };
    let cases = [
        ("exif", jpeg_with_app(1, &exif)),
        ("xmp", jpeg_with_app(1, b"http://ns.adobe.com/xap/1.0/\0")),
        ("icc", jpeg_with_app(2, b"ICC_PROFILE\0\x01\x01")),
        ("app13", jpeg_with_app(13, b"Photoshop 3.0\0")),
        ("app3", jpeg_with_app(3, b"")),
        ("app15", jpeg_with_app(15, b"")),
        (
            "long-app0",
            retag(0xE0, b"JFIF\0\x01\x02\0\0\x01\0\x01\0\0"),
        ),
        ("com", retag(0xFE, b"note ")),
    ];
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    for (case, src) in cases {
        assert!(contains(&src, GPS_MARK), "{case}");
        let (out, kind) = image_fit(&src, ImageKind::Jpeg, EDGE, MAX_PIXELS).unwrap();
        assert_eq!(kind, ImageKind::Jpeg);
        assert!(
            !contains(&out, GPS_MARK) && !contains(&out, b"Exif\0\0"),
            "{case}"
        );
        let mut decoder = JpegDecoder::new_with_options(Cursor::new(&out), options);
        let pixels = decoder.decode().unwrap();
        assert_eq!(decoder.dimensions(), Some((64, 32)), "{case}");
        assert!(decoder.exif().is_none(), "{case}");
        for (got, want) in pixels[..3].iter().zip(COLOR) {
            assert!(got.abs_diff(want) <= 8, "{case} got={got} want={want}");
        }
    }
}

#[test]
fn small_png_metadata_chunks_are_removed_keeping_size() {
    let cases = [
        (*b"tEXt", [b"Comment\0".as_slice(), GPS_MARK].concat()),
        (*b"eXIf", [TIFF_ORIENTATION_1, GPS_MARK].concat()),
        (*b"tIME", vec![7, 234, 12, 10, 9, 0, 0]),
        (*b"prVt", GPS_MARK.to_vec()),
        (
            *b"sPLT",
            [b"pal\0\x08".as_slice(), GPS_MARK, b"\0\0"].concat(),
        ),
    ];
    for (kind, data) in cases {
        let src = png_with_chunks(&[(kind, &data)]);
        assert!(contains(&src, &kind));
        let (out, k) = image_fit(&src, ImageKind::Png, EDGE, MAX_PIXELS).unwrap();
        assert_eq!(k, ImageKind::Png);
        assert!(
            !contains(&out, &kind) && !contains(&out, GPS_MARK),
            "{kind:?}"
        );
        let mut reader = png::Decoder::new(Cursor::new(&out)).read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut buf).unwrap();
        assert_eq!((frame.width, frame.height), (64, 32), "{kind:?}");
        assert_eq!(buf[..4], [COLOR[0], COLOR[1], COLOR[2], 255], "{kind:?}");
    }
}

#[test]
fn standard_files_without_metadata_stay_byte_identical() {
    let encode = |color, pixels: Vec<u8>| {
        let mut out = Vec::new();
        jpeg_encoder::Encoder::new(&mut out, 90)
            .encode(&pixels, 64, 32, color)
            .unwrap();
        out
    };
    let jfif = encode(jpeg_encoder::ColorType::Rgb, COLOR.repeat(64 * 32));
    let adobe = encode(jpeg_encoder::ColorType::Cmyk, vec![0; 64 * 32 * 4]);
    assert!(contains(&jfif, b"\xFF\xE0\0\x10JFIF\0"));
    assert!(contains(&adobe, b"\xFF\xEE\0\x0EAdobe"));
    for src in [jfif, adobe] {
        assert_eq!(
            image_fit(&src, ImageKind::Jpeg, EDGE, MAX_PIXELS)
                .unwrap()
                .0,
            src
        );
    }
    let gama = 45_455u32.to_be_bytes();
    let phys = [0, 0, 11, 19, 0, 0, 11, 19, 1];
    let png = png_with_chunks(&[(*b"gAMA", &gama), (*b"pHYs", &phys)]);
    assert!(contains(&png, b"gAMA") && contains(&png, b"pHYs"));
    assert_eq!(
        image_fit(&png, ImageKind::Png, EDGE, MAX_PIXELS).unwrap().0,
        png
    );
}
