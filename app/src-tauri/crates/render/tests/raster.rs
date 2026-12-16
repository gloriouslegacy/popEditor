//! raster: basic.json(1080×1920, 사진·SVG 로고·글자·도형·회전) 전체 그림 = 2×2 영역 이음 = 띠 높이별 이음(T9.4·T9.1),
//! 글리프 잉크 상자 = TextLayout 위치(T9.8 그림), 이미지 잉크 상자 = `scene::fit_rect`, 잘못된 입력은 오류.

use popeditor_core::{Design, ElementKind, Fit};
use popeditor_render::image_src::{ImageSrc, Rgba};
use popeditor_render::raster::{Raster, RasterError, Region};
use popeditor_render::scene::{self, Draw, Item, Matrix, Paint, Rect, Scene};
use popeditor_render::{layout, Align, FontKey, FontSet, TextInput, TextLayout};
use std::collections::HashMap;

const BASIC: &str = include_str!("../../../../shared/fixtures/design/v1/basic.json");
/// 호출부가 넘기는 출력 최대 변(limits 값과 같은 크기).
const MAX: u32 = 16384;

macro_rules! font {
    ($file:literal) => {
        include_bytes!(concat!("../../../resources/fonts/", $file))
    };
}

const BUILTIN: [(&str, u16, &[u8]); 6] = [
    ("Pretendard", 400, font!("Pretendard-Regular.otf")),
    ("Pretendard", 500, font!("Pretendard-Medium.otf")),
    ("Pretendard", 700, font!("Pretendard-Bold.otf")),
    ("Pretendard", 900, font!("Pretendard-Black.otf")),
    ("Noto Sans KR", 400, font!("NotoSansKR-Regular.otf")),
    ("Noto Sans KR", 700, font!("NotoSansKR-Bold.otf")),
];

const LOGO_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50">
<rect width="100" height="50" fill="#0055ff"/><circle cx="50" cy="25" r="20" fill="#ffcc00"/></svg>"##;

fn fonts() -> Vec<(FontKey, &'static [u8])> {
    let key = |family: &str, weight| FontKey {
        family: family.to_owned(),
        weight,
    };
    BUILTIN.iter().map(|&(f, w, b)| (key(f, w), b)).collect()
}

fn svg(text: &str) -> ImageSrc {
    let tree = usvg::Tree::from_str(text, &usvg::Options::default()).unwrap();
    ImageSrc::Svg(Box::new(tree))
}

/// 가로·세로 그러데이션(원본 400×300 — cover 로 1080 상자에 키워 그림).
fn gradient(w: u32, h: u32) -> ImageSrc {
    let mut pixels = Vec::new();
    for y in 0..h {
        for x in 0..w {
            pixels.extend([(x * 255 / w) as u8, (y * 255 / h) as u8, 128, 255]);
        }
    }
    ImageSrc::Raster(Rgba {
        width: w,
        height: h,
        pixels,
    })
}

/// 왼쪽 절반 파랑·오른쪽 절반 빨강.
fn halves(w: u32, h: u32) -> ImageSrc {
    let mut pixels = Vec::new();
    for _ in 0..h {
        for x in 0..w {
            pixels.extend(if x < w / 2 {
                [0, 0, 255, 255]
            } else {
                [255, 0, 0, 255]
            });
        }
    }
    ImageSrc::Raster(Rgba {
        width: w,
        height: h,
        pixels,
    })
}

/// basic.json + 사진·로고 자산 + 내장 폰트 레이아웃.
fn basic() -> (
    Design,
    HashMap<String, TextLayout>,
    HashMap<String, ImageSrc>,
) {
    let mut d: Design = serde_json::from_str(BASIC).unwrap();
    if let ElementKind::Image(i) = &mut d.elements[1].kind {
        i.src = Some("logo.svg".to_owned());
    }
    let mut set = FontSet::default();
    for (f, w, b) in BUILTIN {
        set.insert(f, w, b);
    }
    let mut layouts = HashMap::new();
    for el in &d.elements {
        if let ElementKind::Text(t) = &el.kind {
            let input = TextInput {
                content: t.text.clone(),
                family: t.font.family.clone(),
                weight: t.font.weight,
                size: t.size as f32,
                line_height: t.line_height as f32,
                width: el.w as f32,
                align: match t.align {
                    popeditor_core::Align::Left => Align::Left,
                    popeditor_core::Align::Center => Align::Center,
                    popeditor_core::Align::Right => Align::Right,
                },
            };
            layouts.insert(el.id.clone(), layout(&input, &set).unwrap());
        }
    }
    let ElementKind::Image(photo) = &d.elements[0].kind else {
        panic!("사진 요소");
    };
    let mut images = HashMap::new();
    images.insert(photo.src.clone().unwrap(), gradient(400, 300));
    images.insert("logo.svg".to_owned(), svg(LOGO_SVG));
    (d, layouts, images)
}

fn region(x: u32, y: u32, w: u32, h: u32) -> Region {
    Region { x, y, w, h }
}

fn px(img: &Rgba, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    img.pixels[i..i + 4].try_into().unwrap()
}

/// pred 가 참인 픽셀의 상자 [왼, 위, 오른(배타), 아래(배타)].
fn ink(img: &Rgba, pred: impl Fn([u8; 4]) -> bool) -> [u32; 4] {
    let mut b = [u32::MAX, u32::MAX, 0, 0];
    for y in 0..img.height {
        for x in 0..img.width {
            if pred(px(img, x, y)) {
                b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
            }
        }
    }
    b
}

/// 영역들을 (x, y) 자리에 붙인 w×h 그림.
fn stitch(w: u32, h: u32, parts: &[(Region, Rgba)]) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    for (r, img) in parts {
        for y in 0..r.h {
            let src = (y * r.w * 4) as usize..((y + 1) * r.w * 4) as usize;
            let at = (((r.y + y) * w + r.x) * 4) as usize;
            out[at..at + (r.w * 4) as usize].copy_from_slice(&img.pixels[src]);
        }
    }
    out
}

#[test]
fn two_by_two_tiles_join_into_the_full_picture() {
    let (d, layouts, images) = basic();
    let s = scene::build(&d, &layouts).unwrap();
    let r = Raster::new(&s, &fonts(), &images, 1080, 1920, MAX).unwrap();
    let full = r.region(region(0, 0, 1080, 1920)).unwrap();
    assert_eq!(
        (full.width, full.height, full.pixels.len()),
        (1080, 1920, 1080 * 1920 * 4)
    );
    let tiles: Vec<(Region, Rgba)> = [(0, 0), (540, 0), (0, 960), (540, 960)]
        .into_iter()
        .map(|(x, y)| {
            let t = region(x, y, 540, 960);
            (t, r.region(t).unwrap())
        })
        .collect();
    assert!(
        stitch(1080, 1920, &tiles) == full.pixels,
        "2×2 이음이 전체와 다름"
    );
    // 그림이 실제로 그려졌다: 사진 그러데이션·빨간 띠·로고 노랑.
    assert_eq!(px(&full, 540, 1800), [0xE6, 0x00, 0x12, 255]);
    assert_eq!(px(&full, 140, 80), [0xFF, 0xCC, 0x00, 255]);
    assert_ne!(px(&full, 10, 10), px(&full, 1000, 1000));
}

#[test]
fn band_height_does_not_change_the_picture() {
    let (d, layouts, images) = basic();
    let s = scene::build(&d, &layouts).unwrap();
    let r = Raster::new(&s, &fonts(), &images, 1080, 1920, MAX).unwrap();
    let full = r.region(region(0, 0, 1080, 1920)).unwrap().pixels;
    for band in [100, 333, 1024] {
        let mut joined = Vec::new();
        for y in (0..1920).step_by(band as usize) {
            let part = r.region(region(0, y, 1080, band.min(1920 - y))).unwrap();
            joined.extend(part.pixels);
        }
        assert!(joined == full, "띠 높이 {band} 의 이음이 전체와 다름");
    }
}

/// 제목 첫 글리프: 잉크 상자 = TextLayout 펜 위치 + 글리프 윤곽 상자(1px 안), 출력 배율 1·0.5.
#[test]
fn glyph_ink_box_matches_layout_position() {
    let (d, layouts, images) = basic();
    let el = d.elements.iter().find(|e| e.id == "a1b2c3d4").unwrap();
    let ElementKind::Text(t) = &el.kind else {
        panic!("제목 텍스트");
    };
    let line = &layouts["a1b2c3d4"].lines[0];
    let g = line.runs[0].glyphs[0];
    let (pen_x, base_y) = (
        el.x as f32 + line.x + g.x_offset,
        el.y as f32 + line.baseline_y - g.y_offset,
    );
    let s = scene::build(&d, &layouts).unwrap();
    let mut run = s
        .items
        .iter()
        .find_map(|i| match &i.draw {
            Draw::Glyphs(r) if r.text.starts_with('봄') => Some(r.clone()),
            _ => None,
        })
        .unwrap();
    run.glyphs.truncate(1);
    let only = Scene {
        items: vec![s.items[0].clone(), item(Draw::Glyphs(run.clone()))],
        ..s
    };
    let fonts = fonts();
    let bytes = fonts.iter().find(|(k, _)| *k == run.font).unwrap().1;
    let face = ttf_parser::Face::parse(bytes, 0).unwrap();
    let bb = face
        .glyph_bounding_box(ttf_parser::GlyphId(g.id as u16))
        .unwrap();
    let em = t.size as f32 / f32::from(face.units_per_em());
    let want = [
        pen_x + f32::from(bb.x_min) * em,
        base_y - f32::from(bb.y_max) * em,
        pen_x + f32::from(bb.x_max) * em,
        base_y - f32::from(bb.y_min) * em,
    ];
    for (w, h, k) in [(1080, 1920, 1.0), (540, 960, 0.5)] {
        let img = Raster::new(&only, &fonts, &images, w, h, MAX)
            .unwrap()
            .region(region(0, 0, w, h))
            .unwrap();
        let got = ink(&img, |p| p != [255, 255, 255, 255]);
        for (g, w) in got.iter().zip(want) {
            assert!(
                (*g as f32 - w * k).abs() <= 1.0,
                "잉크 {got:?} 기대 {want:?}×{k}"
            );
        }
    }
}

fn item(draw: Draw) -> Item {
    Item {
        matrix: Matrix::IDENTITY,
        draw,
    }
}

fn white_bg(w: f32, h: f32) -> Item {
    item(Draw::Rect {
        rect: Rect {
            x: 0.0,
            y: 0.0,
            w,
            h,
        },
        rx: 0.0,
        ry: 0.0,
        paint: Paint {
            fill: Some([255, 255, 255]),
            stroke: None,
        },
    })
}

fn image_scene(fit: Fit, bx: Rect) -> Scene {
    Scene {
        width: 400,
        height: 400,
        items: vec![
            white_bg(400.0, 400.0),
            item(Draw::Image {
                src: "img".to_owned(),
                rect: bx,
                fit,
            }),
        ],
    }
}

/// 잉크 상자(흰색 아닌 곳) = `scene::fit_rect` 를 상자로 자른 곳. 래스터(줄인 사본)·SVG 같음.
#[test]
fn image_ink_box_matches_fit_rect() {
    let bx = Rect {
        x: 50.0,
        y: 50.0,
        w: 300.0,
        h: 300.0,
    };
    let red_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100">
<rect width="200" height="100" fill="#ff0000"/></svg>"##;
    for (fit, src) in [
        (Fit::Contain, halves(800, 400)),
        (Fit::Fill, halves(800, 400)),
        (Fit::Contain, svg(red_svg)),
        (Fit::Cover, halves(800, 400)),
    ] {
        let f = scene::fit_rect(&fit, bx, 200.0, 100.0);
        let clip = [
            f.x.max(bx.x),
            f.y.max(bx.y),
            (f.x + f.w).min(350.0),
            (f.y + f.h).min(350.0),
        ];
        let images = HashMap::from([("img".to_owned(), src)]);
        let s = image_scene(fit.clone(), bx);
        let img = Raster::new(&s, &fonts(), &images, 400, 400, MAX)
            .unwrap()
            .region(region(0, 0, 400, 400))
            .unwrap();
        let got = ink(&img, |p| p != [255, 255, 255, 255]);
        assert_eq!(got.map(|v| v as f32), clip, "{fit:?}");
    }
}

/// cover 는 가운데를 보인다: 800×400(왼 파랑·오른 빨강)이 300 상자에 600×300 으로 놓여 x=200 에서 색이 바뀜.
#[test]
fn cover_shows_the_center_of_a_reduced_raster() {
    let bx = Rect {
        x: 50.0,
        y: 50.0,
        w: 300.0,
        h: 300.0,
    };
    let images = HashMap::from([("img".to_owned(), halves(800, 400))]);
    let s = image_scene(Fit::Cover, bx);
    let img = Raster::new(&s, &fonts(), &images, 400, 400, MAX)
        .unwrap()
        .region(region(0, 0, 400, 400))
        .unwrap();
    assert_eq!(px(&img, 60, 200), [0, 0, 255, 255]);
    assert_eq!(px(&img, 195, 200), [0, 0, 255, 255]);
    assert_eq!(px(&img, 205, 200), [255, 0, 0, 255]);
    assert_eq!(px(&img, 340, 200), [255, 0, 0, 255]);
    assert_eq!(px(&img, 30, 200), [255, 255, 255, 255]);
}

#[test]
fn bad_inputs_are_errors() {
    let (d, layouts, mut images) = basic();
    let s = scene::build(&d, &layouts).unwrap();
    let r = Raster::new(&s, &fonts(), &images, 1080, 1920, MAX).unwrap();
    for bad in [
        region(0, 0, 0, 10),
        region(0, 0, 1081, 10),
        region(1000, 1900, 81, 20),
        region(u32::MAX, 0, 2, 2),
    ] {
        assert_eq!(r.region(bad).unwrap_err(), RasterError::BadRegion(bad));
    }
    for (w, h, max) in [(0, 1920, MAX), (1080, 1920, 1919), (1081, 1080, 1080)] {
        assert_eq!(
            Raster::new(&s, &fonts(), &images, w, h, max).err(),
            Some(RasterError::BadSize {
                width: w,
                height: h
            })
        );
    }
    Raster::new(&s, &fonts(), &images, 1080, 1920, 1920).unwrap();
    assert!(matches!(
        Raster::new(&s, &fonts()[4..], &images, 1080, 1920, MAX),
        Err(RasterError::NoFont(k)) if k.family == "Pretendard"
    ));
    let broken: Vec<(FontKey, &[u8])> = fonts()
        .into_iter()
        .map(|(k, _)| (k, &b"nope"[..]))
        .collect();
    assert!(matches!(
        Raster::new(&s, &broken, &images, 1080, 1920, MAX),
        Err(RasterError::BrokenFont(_))
    ));
    images.remove("logo.svg");
    assert_eq!(
        Raster::new(&s, &fonts(), &images, 1080, 1920, MAX).err(),
        Some(RasterError::NoImage {
            src: "logo.svg".to_owned()
        })
    );
    let short = ImageSrc::Raster(Rgba {
        width: 10,
        height: 10,
        pixels: vec![0; 12],
    });
    let images = HashMap::from([("img".to_owned(), short)]);
    let s = image_scene(
        Fit::Fill,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        },
    );
    assert_eq!(
        Raster::new(&s, &fonts(), &images, 400, 400, MAX).err(),
        Some(RasterError::BrokenImage {
            src: "img".to_owned()
        })
    );
}
