//! image_src: PNG·JPEG → RGBA(색 형식·EXIF 방향) · 헤더 픽셀 상한(압축 폭탄) · 0 크기 · 깨진 바이트
//! · SVG 트리(다시 정리·파일 href 안 읽음·data 는 PNG·JPEG 만·gzip 거부) · SVG 글자는 넘긴 글꼴만(F9).

use popeditor_render::image_src::{decode, ImageSrc, Rgba, SrcError, SrcKind};

const MAX_PIXELS: u64 = 40_000_000;

fn make_png(w: u32, h: u32, color: png::ColorType, pixel: &[u8]) -> Vec<u8> {
    let pixels = pixel.repeat((w * h) as usize);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    out
}

fn make_jpeg(w: u16, h: u16) -> Vec<u8> {
    let pixels = [10u8, 200, 30].repeat(usize::from(w) * usize::from(h));
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 90)
        .encode(&pixels, w, h, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    out
}

fn raster(bytes: &[u8], kind: SrcKind) -> Rgba {
    match decode(bytes, kind, MAX_PIXELS, &[]).unwrap() {
        (ImageSrc::Raster(img), false) => img,
        _ => panic!("expected raster without text"),
    }
}

fn svg(text: &str) -> usvg::Tree {
    svg_with(text, &[]).0
}

fn svg_with(text: &str, fonts: &[&'static [u8]]) -> (usvg::Tree, bool) {
    match decode(text.as_bytes(), SrcKind::Svg, MAX_PIXELS, fonts).unwrap() {
        (ImageSrc::Svg(tree), has_text) => (*tree, has_text),
        (ImageSrc::Raster(_), _) => panic!("expected svg"),
    }
}

/// JPEG SOF0 의 세로·가로 바이트를 바꾼다(마커 2 · 길이 2 · 정밀도 1 · 세로 2 · 가로 2).
fn patch_jpeg_size(jpeg: &mut [u8], h: u16, w: u16) {
    let sof = jpeg.windows(2).position(|m| m == [0xFF, 0xC0]).unwrap();
    jpeg[sof + 5..sof + 7].copy_from_slice(&h.to_be_bytes());
    jpeg[sof + 7..sof + 9].copy_from_slice(&w.to_be_bytes());
}

#[test]
fn png_color_types_become_rgba_at_original_size() {
    let cases: [(png::ColorType, &[u8], [u8; 4]); 4] = [
        (png::ColorType::Grayscale, &[90], [90, 90, 90, 255]),
        (png::ColorType::GrayscaleAlpha, &[90, 7], [90, 90, 90, 7]),
        (png::ColorType::Rgb, &[1, 2, 3], [1, 2, 3, 255]),
        (png::ColorType::Rgba, &[1, 2, 3, 4], [1, 2, 3, 4]),
    ];
    for (color, pixel, want) in cases {
        let img = raster(&make_png(3000, 5, color, pixel), SrcKind::Png);
        assert_eq!((img.width, img.height), (3000, 5), "{color:?}");
        assert_eq!(img.pixels.len(), 3000 * 5 * 4);
        assert!(img.pixels.chunks(4).all(|p| p == want), "{color:?}");
    }
}

#[test]
fn jpeg_becomes_rgba_and_exif_orientation_is_applied() {
    let img = raster(&make_jpeg(40, 10), SrcKind::Jpeg);
    assert_eq!((img.width, img.height, img.pixels.len()), (40, 10, 1600));
    let p = &img.pixels[..4];
    assert!(p[0].abs_diff(10) <= 3 && p[1].abs_diff(200) <= 3 && p[2].abs_diff(30) <= 3);
    assert_eq!(p[3], 255);

    // APP1 Exif(II, IFD0 에 0x0112 = 6 하나) → 90° 돌려 가로·세로가 바뀐다.
    let mut tiff =
        b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
    let len = (tiff.len() + 2) as u16;
    let mut app1 = vec![0xFF, 0xE1];
    app1.extend_from_slice(&len.to_be_bytes());
    app1.append(&mut tiff);
    let mut jpeg = make_jpeg(40, 10);
    jpeg.splice(2..2, app1);
    let rotated = raster(&jpeg, SrcKind::Jpeg);
    assert_eq!((rotated.width, rotated.height), (10, 40));
}

#[test]
fn header_over_pixel_limit_is_rejected_before_decode() {
    // 헤더만 있는 20000×20000 PNG — 디코드했다면 데이터가 없어 Png 오류가 났을 것이다.
    let mut header = Vec::new();
    drop(
        png::Encoder::new(&mut header, 20_000, 20_000)
            .write_header()
            .unwrap(),
    );
    let mut jpeg = make_jpeg(16, 16);
    patch_jpeg_size(&mut jpeg, 20_000, 20_000);
    for (bytes, kind) in [(header, SrcKind::Png), (jpeg, SrcKind::Jpeg)] {
        let err = decode(&bytes, kind, MAX_PIXELS, &[]).unwrap_err();
        assert!(
            matches!(
                err,
                SrcError::TooManyPixels {
                    width: 20_000,
                    height: 20_000,
                    max_pixels: MAX_PIXELS
                }
            ),
            "{kind:?} {err}"
        );
    }
}

#[test]
fn zero_size_is_rejected() {
    let mut jpeg = make_jpeg(16, 16);
    patch_jpeg_size(&mut jpeg, 16, 0);
    assert!(decode(&jpeg, SrcKind::Jpeg, MAX_PIXELS, &[]).is_err());
    let mut png = make_png(1, 1, png::ColorType::Rgba, &[0, 0, 0, 0]);
    // IHDR 가로(시그니처 8 · 길이 4 · 종류 4 뒤). CRC 가 어긋나도 디코더가 받으면 0 크기 검사가 막는다.
    png[16..20].copy_from_slice(&0u32.to_be_bytes());
    assert!(decode(&png, SrcKind::Png, MAX_PIXELS, &[]).is_err());
    for body in [r#"width="0" height="10""#, r#"width="10" height="0""#] {
        let text = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {body}/>"#);
        assert!(matches!(
            decode(text.as_bytes(), SrcKind::Svg, MAX_PIXELS, &[]),
            Err(SrcError::Svg(usvg::Error::InvalidSize))
        ));
    }
}

#[test]
fn broken_bytes_are_rejected() {
    let garbage = b"not an image at all".as_slice();
    assert!(matches!(
        decode(garbage, SrcKind::Png, MAX_PIXELS, &[]),
        Err(SrcError::Png(_))
    ));
    assert!(matches!(
        decode(garbage, SrcKind::Jpeg, MAX_PIXELS, &[]),
        Err(SrcError::Jpeg(_))
    ));
    assert!(matches!(
        decode(garbage, SrcKind::Svg, MAX_PIXELS, &[]),
        Err(SrcError::Clean(_))
    ));
    let png = make_png(3000, 3000, png::ColorType::Rgb, &[1, 2, 3]);
    assert!(matches!(
        decode(&png[..png.len() / 2], SrcKind::Png, MAX_PIXELS, &[]),
        Err(SrcError::Png(_))
    ));
    let jpeg = make_jpeg(64, 64);
    assert!(decode(&jpeg[..jpeg.len() / 2], SrcKind::Jpeg, MAX_PIXELS, &[]).is_err());
    // svgz(gzip)는 압축 해제 전에 정리 단계가 거부한다.
    assert!(matches!(
        decode(&[0x1f, 0x8b, 8, 0], SrcKind::Svg, MAX_PIXELS, &[]),
        Err(SrcError::Clean(_))
    ));
}

#[test]
fn uncleaned_svg_is_rejected_or_loses_images() {
    let entity = r#"<!DOCTYPE svg [<!ENTITY a "aaaa">]><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text>&a;</text></svg>"#;
    assert!(matches!(
        decode(entity.as_bytes(), SrcKind::Svg, MAX_PIXELS, &[]),
        Err(SrcError::Clean(_))
    ));
    // 중첩 SVG(gzip 머리 1f 8b 08)·GIF data 이미지는 PNG·JPEG 가 아니라 열지 않는다.
    for href in [
        "data:image/svg+xml;base64,H4sIAAAAAAAA/w==",
        "data:image/gif;base64,R0lGODlhAQABAAAAACwAAAAAAQABAAACAkQBADs=",
        "data:text/plain;base64,H4sIAAAAAAAA/w==",
    ] {
        let text = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="{href}" width="10" height="10"/></svg>"#
        );
        match decode(text.as_bytes(), SrcKind::Svg, MAX_PIXELS, &[]) {
            Ok((ImageSrc::Svg(tree), _)) => assert_eq!(image_count(tree.root()), 0, "{href}"),
            Ok((ImageSrc::Raster(_), _)) => panic!("expected svg"),
            Err(e) => assert!(matches!(e, SrcError::Clean(_)), "{href} {e}"),
        }
    }
}

fn image_count(g: &usvg::Group) -> usize {
    g.children()
        .iter()
        .map(|n| match n {
            usvg::Node::Group(g) => image_count(g),
            usvg::Node::Image(_) => 1,
            _ => 0,
        })
        .sum()
}

#[test]
fn svg_external_href_is_not_read_and_fontdb_is_empty() {
    let path = std::env::temp_dir().join(format!("popeditor-image-src-{}.png", std::process::id()));
    std::fs::write(&path, make_png(2, 2, png::ColorType::Rgb, &[1, 2, 3])).unwrap();
    let text = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
<image href="{}" width="10" height="10"/>
<image href="file://{}" width="10" height="10"/>
<text x="1" y="9" font-family="sans-serif">A</text></svg>"#,
        path.display(),
        path.display()
    );
    // 기본 Options 라면 같은 SVG 에서 파일을 읽는다 — 시험이 실제 파일을 가리키는지 확인.
    let loaded = usvg::Tree::from_str(&text, &usvg::Options::default()).unwrap();
    let tree = svg(&text);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(image_count(loaded.root()), 1);
    assert_eq!(image_count(tree.root()), 0);
    assert_eq!(tree.fontdb().len(), 0);
    assert!(!tree.has_text_nodes());
}

#[test]
fn svg_data_image_and_shapes_are_kept() {
    let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    let tree = svg(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10">
<rect width="5" height="5" fill="red"/><image href="{png}" width="1" height="1"/></svg>"#
    ));
    assert_eq!((tree.size().width(), tree.size().height()), (20.0, 10.0));
    assert_eq!(image_count(tree.root()), 1);
    assert_eq!(tree.root().children().len(), 2);
}

const FONTS: [&[u8]; 2] = [
    include_bytes!("../../../resources/fonts/Pretendard-Regular.otf"),
    include_bytes!("../../../resources/fonts/NotoSansKR-Regular.otf"),
];

const TEXT_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
<text x="1" y="20">A</text><text x="1" y="40" font-family="sans-serif">B</text>
<text x="1" y="60" font-family="serif, monospace">C</text>
<text x="1" y="80" font-family="NoSuchFont, cursive, fantasy">가</text></svg>"#;

fn texts(g: &usvg::Group) -> Vec<usvg::Text> {
    g.children()
        .iter()
        .flat_map(|n| match n {
            usvg::Node::Group(g) => texts(g),
            usvg::Node::Text(t) => vec![(**t).clone()],
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn svg_text_is_drawn_with_given_fonts_only() {
    let (tree, has_text) = svg_with(TEXT_SVG, &FONTS);
    assert!(has_text);
    // 넘긴 두 글꼴만 실림 — 시스템 글꼴·파일 경로 원본 없음.
    let db = tree.fontdb();
    assert_eq!(db.len(), 2);
    assert!(db
        .faces()
        .all(|f| matches!(f.source, usvg::fontdb::Source::Binary(_))));
    let texts = texts(tree.root());
    assert_eq!(texts.len(), 4);
    for text in &texts {
        assert!(!text.flattened().children().is_empty());
        for glyph in text.layouted().iter().flat_map(|s| &s.positioned_glyphs) {
            assert_ne!(glyph.id.0, 0, "notdef");
            let face = db.face(glyph.font).unwrap();
            // 이름 없음·일반·모르는 패밀리는 모두 첫 글꼴(기본)로.
            assert_eq!(face.families[0].0, "Pretendard");
        }
    }
}

#[test]
fn svg_text_flag_holds_without_fonts_and_is_false_without_text() {
    let (tree, has_text) = svg_with(TEXT_SVG, &[]);
    assert!(has_text);
    assert!(!tree.has_text_nodes());
    let (tree, has_text) = svg_with(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="5"/></svg>"#,
        &FONTS,
    );
    assert!(!has_text);
    assert_eq!(tree.root().children().len(), 1);
}
