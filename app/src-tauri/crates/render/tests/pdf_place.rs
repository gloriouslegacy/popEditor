//! pdf 자리: 회전된 사각형·cover 이미지 두 개(같은 src)의 내용 스트림 cm 행렬·자르기 사각형이 scene 행렬과 같고,
//! 같은 src 이미지는 PDF 이미지 객체 하나다(raster 와 같은 자리·자르기).

use pdf_extract::content::{Content, Operation};
use pdf_extract::{Document, Object};
use popeditor_core::Fit;
use popeditor_render::image_src::{ImageSrc, Rgba};
use popeditor_render::pdf;
use popeditor_render::scene::{Draw, Item, Matrix, Paint, Rect, Scene};
use std::collections::HashMap;

/// limits.json `pdfPageMaxMm` 과 같은 값(호출부가 넘김).
const MAX_MM: u32 = 5080;

#[test]
fn content_matrices_and_clip_follow_the_scene() {
    let (sin, cos) = 30f32.to_radians().sin_cos();
    let turn = Matrix {
        a: cos,
        b: sin,
        c: -sin,
        d: cos,
        e: 120.5,
        f: -40.25,
    };
    let shift = Matrix {
        f: 900.0,
        ..Matrix::IDENTITY
    };
    let bx = Rect {
        x: 100.0,
        y: 100.0,
        w: 600.0,
        h: 300.0,
    };
    let fill = |c| Paint {
        fill: Some(c),
        stroke: None,
    };
    let rect = |rect, c| Draw::Rect {
        rect,
        rx: 0.0,
        ry: 0.0,
        paint: fill(c),
    };
    let photo = || Draw::Image {
        src: "photo".to_owned(),
        rect: bx,
        fit: Fit::Cover,
    };
    let page_box = Rect {
        x: 0.0,
        y: 0.0,
        w: 1080.0,
        h: 1920.0,
    };
    let items = [
        (Matrix::IDENTITY, rect(page_box, [255; 3])),
        (turn, rect(bx, [0, 85, 255])),
        (turn, photo()),
        (shift, photo()),
    ];
    let scene = Scene {
        width: 1080,
        height: 1920,
        items: items.map(|(matrix, draw)| Item { matrix, draw }).into(),
    };
    let images = HashMap::from([("photo".to_owned(), gradient(400, 300))]);
    let out = pdf::write(&scene, &[], &images, (1080, 1920), 72, MAX_MM).unwrap();
    let doc = Document::load_mem(&out.bytes).unwrap();
    assert_eq!(image_count(&doc), 1, "같은 src 는 이미지 객체 하나");
    // krilla 는 행렬을 합쳐 페이지 좌표(y 위쪽, 높이 1920pt)로 쓴다: 페이지 = 뒤집기 ∘ 항목 행렬.
    let page = |m: Matrix| {
        mul(
            [1.0, 0.0, 0.0, -1.0, 0.0, 1920.0],
            [m.a, m.b, m.c, m.d, m.e, m.f],
        )
    };
    let (mut cms, mut clips, mut pts) = (Vec::new(), Vec::new(), Vec::new());
    for (op, v) in page_ops(&doc) {
        match op.as_str() {
            "cm" => cms.push(v),
            "m" => pts = v,
            "l" => pts.extend(v),
            "W" => clips.push(pts.clone()),
            _ => {}
        }
    }
    let near = |a: &[f32], b: &[f32]| {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    };
    assert!(cms.iter().any(|c| near(c, &page(turn))), "{cms:?}");
    // cover: 400×300 → 600×450 을 상자 세로 가운데(y = 100 + (300 − 450)/2 = 25)에 놓고, 이미지 단위
    // 사각형은 위아래를 뒤집는다. 자르기 = 상자 네 모서리를 같은 행렬로 옮긴 점.
    let place = mul(
        [1.0, 0.0, 0.0, 1.0, 100.0, 25.0],
        [600.0, 0.0, 0.0, -450.0, 0.0, 450.0],
    );
    let corners = [
        (100.0, 100.0),
        (700.0, 100.0),
        (700.0, 400.0),
        (100.0, 400.0),
    ];
    for m in [turn, shift] {
        assert!(cms.iter().any(|c| near(c, &mul(page(m), place))), "{cms:?}");
        let at = |(x, y)| mul(page(m), [1.0, 0.0, 0.0, 1.0, x, y])[4..].to_vec();
        let want: Vec<f32> = corners.into_iter().flat_map(at).collect();
        assert!(clips.iter().any(|c| near(c, &want)), "{clips:?}");
    }
}

/// 행렬 곱 p∘q(q 를 먼저), [a b c d e f].
fn mul(p: [f32; 6], q: [f32; 6]) -> [f32; 6] {
    [
        p[0] * q[0] + p[2] * q[1],
        p[1] * q[0] + p[3] * q[1],
        p[0] * q[2] + p[2] * q[3],
        p[1] * q[2] + p[3] * q[3],
        p[0] * q[4] + p[2] * q[5] + p[4],
        p[1] * q[4] + p[3] * q[5] + p[5],
    ]
}

/// 첫 페이지 내용 스트림의 (연산자, 숫자 피연산자).
fn page_ops(doc: &Document) -> Vec<(String, Vec<f32>)> {
    let page = doc.get_page_content(doc.get_pages()[&1]).unwrap();
    let num = |o: &Object| o.as_float().ok();
    let op = |o: Operation| (o.operator, o.operands.iter().filter_map(num).collect());
    let content = Content::decode(&page).unwrap();
    content.operations.into_iter().map(op).collect()
}

fn image_count(doc: &Document) -> usize {
    let streams = doc.objects.values().filter_map(|o| o.as_stream().ok());
    let image = |s: &&pdf_extract::Stream| {
        s.dict.get(b"Subtype").and_then(|t| t.as_name()).ok() == Some(b"Image")
    };
    streams.filter(image).count()
}

fn gradient(w: u32, h: u32) -> ImageSrc {
    let px = |x, y| [(x * 255 / w) as u8, (y * 255 / h) as u8, 128, 255];
    let pixels = (0..h)
        .flat_map(|y| (0..w).flat_map(move |x| px(x, y)))
        .collect();
    ImageSrc::Raster(Rgba {
        width: w,
        height: h,
        pixels,
    })
}
