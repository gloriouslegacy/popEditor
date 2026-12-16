//! raster 도형·이미지 세부: 회전 90° 사각형·둥근 사각형·선 두께·출력 배율 sx≠sy·반투명 PNG 가장자리를
//! 화면 수식(scene 행렬·SVG 도형 규칙)으로 계산한 값과 대조, 필터(blur) SVG 가 띠 경계에서 끊기지 않음.

use popeditor_core::{Design, Fit};
use popeditor_render::image_src::{ImageSrc, Rgba};
use popeditor_render::raster::{Raster, Region};
use popeditor_render::scene::{self, Draw, Item, Matrix, Paint, Rect, Scene};
use std::collections::HashMap;
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

const MAX: u32 = 16384;
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// 요소 하나짜리 400×400 시안(흰 배경)의 장면.
fn one(element: &str) -> Scene {
    let json = format!(
        r##"{{"v":1,"canvas":{{"w":400,"h":400,"background":"#FFFFFF"}},"elements":[{element}]}}"##
    );
    let d: Design = serde_json::from_str(&json).unwrap();
    scene::build(&d, &HashMap::new()).unwrap()
}

fn draw(s: &Scene, images: &HashMap<String, ImageSrc>, w: u32, h: u32) -> Rgba {
    let region = Region { x: 0, y: 0, w, h };
    let r = Raster::new(s, &[], images, w, h, MAX).unwrap();
    r.region(region).unwrap()
}

fn px(img: &Rgba, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    img.pixels[i..i + 4].try_into().unwrap()
}

/// 흰색이 아닌 픽셀의 상자 [왼, 위, 오른(배타), 아래(배타)].
fn ink(img: &Rgba) -> [f32; 4] {
    let mut b = [u32::MAX, u32::MAX, 0, 0];
    for y in 0..img.height {
        for x in 0..img.width {
            if px(img, x, y) != WHITE {
                b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
            }
        }
    }
    b.map(|v| v as f32)
}

fn near(got: [f32; 4], want: [f32; 4]) {
    let ok = got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 1.0);
    assert!(ok, "잉크 {got:?} 기대 {want:?}");
}

fn apply(m: &Matrix, x: f32, y: f32) -> (f32, f32) {
    (m.a * x + m.c * y + m.e, m.b * x + m.d * y + m.f)
}

const RECT: &str = r##"{"id":"r1","kind":"shape","geom":"rect","x":100,"y":50,"w":200,"h":100,
"rotation":ROT,"fill":"#000000","stroke":null,"radius":RAD}"##;

#[test]
fn rotated_rect_ink_matches_scene_matrix() {
    let s = one(&RECT.replace("ROT", "90.0").replace("RAD", "0"));
    let m = s.items[1].matrix;
    let pts = [(100.0, 50.0), (300.0, 50.0), (100.0, 150.0), (300.0, 150.0)];
    let pts = pts.map(|(x, y)| apply(&m, x, y));
    let (xs, ys) = (pts.map(|p| p.0), pts.map(|p| p.1));
    let min = |v: [f32; 4]| v.into_iter().fold(f32::MAX, f32::min);
    let max = |v: [f32; 4]| v.into_iter().fold(f32::MIN, f32::max);
    let want = [min(xs), min(ys), max(xs), max(ys)];
    near(ink(&draw(&s, &HashMap::new(), 400, 400)), want);
    assert_eq!(want.map(f32::round), [150.0, 0.0, 250.0, 200.0]);
}

/// SVG rect rx: 모서리는 (x+r, y+r) 중심 반지름 r 의 원호 — 1px 밖은 흰색, 1px 안은 검정.
#[test]
fn rounded_rect_corners_follow_the_arc() {
    let s = one(&RECT.replace("ROT", "0.0").replace("RAD", "40"));
    let img = draw(&s, &HashMap::new(), 400, 400);
    near(ink(&img), [100.0, 50.0, 300.0, 150.0]);
    for (x, y) in [
        (102, 52),
        (108, 58),
        (115, 60),
        (120, 70),
        (130, 55),
        (200, 51),
    ] {
        let d = ((x as f32 + 0.5 - 140.0).hypot(y as f32 + 0.5 - 90.0)).max(0.0);
        let in_arc = x >= 140 || y >= 90 || d <= 39.0;
        let out_arc = x < 140 && y < 90 && d >= 41.0;
        let p = px(&img, x, y);
        if in_arc {
            assert_eq!(p, [0, 0, 0, 255], "({x},{y}) d={d}");
        } else if out_arc {
            assert_eq!(p, WHITE, "({x},{y}) d={d}");
        }
    }
}

/// 선 = 상자 세로 중앙의 가로선, 두께만큼 위아래로 반씩(butt 끝), fill 은 그리지 않음.
#[test]
fn line_stroke_has_width_and_no_fill() {
    let s = one(
        r##"{"id":"l1","kind":"shape","geom":"line","x":50,"y":100,"w":300,"h":20,"rotation":0.0,
        "fill":"#FF0000","stroke":{"color":"#000000","width":4}}"##,
    );
    let img = draw(&s, &HashMap::new(), 400, 400);
    near(ink(&img), [50.0, 108.0, 350.0, 112.0]);
    assert_eq!(px(&img, 200, 109), [0, 0, 0, 255]);
    assert_eq!(px(&img, 200, 105), WHITE);
}

#[test]
fn output_scale_can_differ_per_axis() {
    let s = one(&RECT.replace("ROT", "0.0").replace("RAD", "0"));
    let img = draw(&s, &HashMap::new(), 800, 200);
    near(
        ink(&img),
        [100.0 * 2.0, 50.0 * 0.5, 300.0 * 2.0, 150.0 * 0.5],
    );
}

fn item(draw: Draw) -> Item {
    Item {
        matrix: Matrix::IDENTITY,
        draw,
    }
}

fn image_scene(w: u32, h: u32, bx: Rect) -> Scene {
    let bg = Draw::Rect {
        rect: Rect {
            x: 0.0,
            y: 0.0,
            w: w as f32,
            h: h as f32,
        },
        rx: 0.0,
        ry: 0.0,
        paint: Paint {
            fill: Some([255, 255, 255]),
            stroke: None,
        },
    };
    let image = Draw::Image {
        src: "img".to_owned(),
        rect: bx,
        fit: Fit::Contain,
    };
    Scene {
        width: w,
        height: h,
        items: vec![item(bg), item(image)],
    }
}

/// 200×100(x<101 검정 α128, 나머지 초록 α0)을 100×50 으로 줄여 흰색 위에: 미리 곱한 알파로 줄여야
/// 투명 초록이 번지지 않는다. 검정 α128 → 255×(1−128/255)=127, 경계 열(α64) → 191, 투명 → 흰색.
#[test]
fn translucent_png_edge_does_not_bleed_hidden_color() {
    let mut pixels = Vec::new();
    for _ in 0..100 {
        for x in 0..200 {
            pixels.extend(if x < 101 {
                [0, 0, 0, 128]
            } else {
                [0, 255, 0, 0]
            });
        }
    }
    let src = ImageSrc::Raster(Rgba {
        width: 200,
        height: 100,
        pixels,
    });
    let images = HashMap::from([("img".to_owned(), src)]);
    let bx = Rect {
        x: 50.0,
        y: 50.0,
        w: 100.0,
        h: 50.0,
    };
    let img = draw(&image_scene(400, 400, bx), &images, 400, 400);
    for x in 50..150 {
        let [r, g, b, a] = px(&img, x, 75);
        assert!(r == g && g == b && a == 255, "x={x} {:?}", [r, g, b, a]);
        let want = match x {
            ..100 => 127,
            100 => 191,
            _ => 255,
        };
        assert!(r.abs_diff(want) <= 1, "x={x} r={r} 기대 {want}");
    }
}

const BLUR_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
<filter id="b" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="8"/></filter>
<rect x="25" y="25" width="50" height="50" fill="#000000" filter="url(#b)"/></svg>"##;

/// 흐림 영역(출력 y 약 100~400)이 내부 띠 경계(256)를 지난다: 띠 높이 100·256 으로 이은 그림 = 전체 그림,
/// 그리고 띠 없이 resvg 로 한 장에 그린 그림과 채널 차 2 이내(필터가 띠에서 끊기지 않음).
#[test]
fn blurred_svg_is_not_cut_at_band_edges() {
    let tree = usvg::Tree::from_str(BLUR_SVG, &usvg::Options::default()).unwrap();
    let images = HashMap::from([("img".to_owned(), ImageSrc::Svg(Box::new(tree)))]);
    let bx = Rect {
        x: 50.0,
        y: 100.0,
        w: 300.0,
        h: 300.0,
    };
    let s = image_scene(400, 600, bx);
    let r = Raster::new(&s, &[], &images, 400, 600, MAX).unwrap();
    let full = r
        .region(Region {
            x: 0,
            y: 0,
            w: 400,
            h: 600,
        })
        .unwrap();
    for band in [100u32, 256] {
        let mut joined = Vec::new();
        for y in (0..600).step_by(band as usize) {
            let h = band.min(600 - y);
            joined.extend(r.region(Region { x: 0, y, w: 400, h }).unwrap().pixels);
        }
        assert!(
            joined == full.pixels,
            "띠 높이 {band} 의 이음이 전체와 다름"
        );
    }
    let tree = usvg::Tree::from_str(BLUR_SVG, &usvg::Options::default()).unwrap();
    let mut whole = Pixmap::new(400, 600).unwrap();
    whole.fill(Color::WHITE);
    let mut layer = Pixmap::new(400, 600).unwrap();
    let ts = Transform::from_row(3.0, 0.0, 0.0, 3.0, 50.0, 100.0);
    resvg::render(&tree, ts, &mut layer.as_mut());
    let plain = PixmapPaint::default();
    whole.draw_pixmap(0, 0, layer.as_ref(), &plain, Transform::identity(), None);
    let worst = whole
        .pixels()
        .iter()
        .zip(full.pixels.as_chunks::<4>().0)
        .map(|(w, g)| {
            let w = w.demultiply();
            let w = [w.red(), w.green(), w.blue(), w.alpha()];
            w.iter().zip(g).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
        })
        .max()
        .unwrap();
    assert!(worst <= 2, "띠 없이 그린 그림과 최대 채널 차 {worst}");
    assert_ne!(
        px(&full, 200, 256),
        WHITE,
        "흐림이 띠 경계에 걸쳐 있어야 함"
    );
}
