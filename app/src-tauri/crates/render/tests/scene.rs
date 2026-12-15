//! scene = 화면 canvas/svg.ts·DesignView 와 같은 입력(basic.json + 레이아웃 fixture), 같은 숫자.
//! 기대값은 app/src/canvas/DesignView.test.tsx 와 같은 자리에서 가져온다.

use popeditor_core::{Design, ElementKind, Fit, Geom};
use popeditor_render::scene::{self, Draw, Item, Matrix, Rect, SceneError, Stroke};
use popeditor_render::{PathError, PathSeg, TextLayout};
use serde_json::Value;
use std::collections::HashMap;

const BASIC: &str = include_str!("../../../../shared/fixtures/design/v1/basic.json");
const MIXED: &str = include_str!("../../../../shared/fixtures/layout/mixed_ko_en.json");
const FALLBACK: &str = include_str!("../../../../shared/fixtures/layout/fallback_han_emoji.json");

fn fixture(json: &str) -> (String, TextLayout) {
    let v: Value = serde_json::from_str(json).unwrap();
    let content = v["input"]["content"].as_str().unwrap().to_owned();
    (
        content,
        serde_json::from_value(v["layout"].clone()).unwrap(),
    )
}

/// DesignView.test.tsx fixtureDesign 과 같다: 제목·가격 글자를 fixture 입력으로, 로고 자리에 자산.
fn design() -> (Design, HashMap<String, TextLayout>) {
    let mut d: Design = serde_json::from_str(BASIC).unwrap();
    let mut layouts = HashMap::new();
    for (id, json) in [("a1b2c3d4", MIXED), ("c0ffee01", FALLBACK)] {
        let (content, layout) = fixture(json);
        let el = d.elements.iter_mut().find(|e| e.id == id).unwrap();
        let ElementKind::Text(t) = &mut el.kind else {
            panic!("텍스트 요소");
        };
        t.text = content;
        layouts.insert(id.to_owned(), layout);
    }
    if let ElementKind::Image(i) = &mut d.elements[1].kind {
        i.src = Some("aaaa.png".to_owned());
    }
    (d, layouts)
}

fn build() -> Vec<Item> {
    let (d, l) = design();
    scene::build(&d, &l).unwrap().items
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn apply(m: &Matrix, x: f32, y: f32) -> (f32, f32) {
    (m.a * x + m.c * y + m.e, m.b * x + m.d * y + m.f)
}

fn shape_items(items: &[Item]) -> Vec<&Item> {
    let shape = |i: &&Item| {
        matches!(
            i.draw,
            Draw::Rect { .. } | Draw::Ellipse { .. } | Draw::Line { .. } | Draw::Path { .. }
        )
    };
    items.iter().skip(1).filter(shape).collect()
}

#[test]
fn background_then_items_in_element_order() {
    let s = {
        let (d, l) = design();
        scene::build(&d, &l).unwrap()
    };
    assert_eq!((s.width, s.height), (1080, 1920));
    let Draw::Rect { rect, paint, .. } = &s.items[0].draw else {
        panic!("배경 사각형");
    };
    assert_eq!(
        *rect,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 1080.0,
            h: 1920.0
        }
    );
    assert_eq!(paint.fill, Some([255, 255, 255]));
    assert_eq!(s.items[0].matrix, Matrix::IDENTITY);
    assert!(matches!(&s.items[1].draw, Draw::Image { src, .. } if src.starts_with("9f86")));
    assert!(matches!(&s.items[2].draw, Draw::Image { src, .. } if src == "aaaa.png"));
    assert!(matches!(s.items.last().unwrap().draw, Draw::Path { .. }));
}

#[test]
fn text_lines_place_like_svg_text_lines() {
    let (content, layout) = fixture(MIXED);
    let items = build();
    let runs: Vec<_> = items
        .iter()
        .filter_map(|i| match &i.draw {
            Draw::Glyphs(r) if r.size == 96.0 => Some((i, r)),
            _ => None,
        })
        .collect();
    let texts: Vec<_> = runs.iter().map(|(_, r)| r.text.as_str()).collect();
    assert_eq!(
        texts,
        ["Hello 세계,", "popEditor로", "만든 포스터", "2026년"]
    );
    let (item, first) = runs[0];
    assert_eq!(item.matrix, Matrix::IDENTITY);
    assert_eq!(first.color, [0x11, 0x11, 0x11]);
    let g = &layout.lines[0].runs[0].glyphs[0];
    assert!(near(
        first.glyphs[0].x,
        90.0 + layout.lines[0].x + g.x_offset
    ));
    assert!(near(first.glyphs[0].y, 200.0 + 22.93 - g.y_offset));
    assert!(near(runs[3].1.glyphs[0].y, 200.0 + 109.33));
    assert!(content.contains(first.text.as_str()));
}

#[test]
fn fallback_runs_keep_font_and_continue_pen() {
    let items = build();
    let runs: Vec<_> = items
        .iter()
        .filter_map(|i| match &i.draw {
            Draw::Glyphs(r) if r.size == 64.0 => Some(r),
            _ => None,
        })
        .collect();
    let texts: Vec<_> = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["漢字", " 테스트 😀"]);
    assert_eq!(runs[0].font.family, "Noto Sans KR");
    assert_eq!(
        (runs[1].font.family.as_str(), runs[1].font.weight),
        ("Pretendard", 400)
    );
    let (_, layout) = fixture(FALLBACK);
    let first = &layout.lines[0].runs[0];
    assert!(near(
        runs[1].glyphs[0].x,
        -20.0 + layout.lines[0].x + first.width
    ));
    assert_eq!(runs[1].glyphs[0].cluster, 0);
    assert_eq!(runs[0].color, [0xE6, 0x00, 0x12]);
}

#[test]
fn rotation_is_box_center_clockwise_like_transform_of() {
    let items = build();
    let price = items
        .iter()
        .find(|i| matches!(&i.draw, Draw::Glyphs(r) if r.size == 64.0));
    let m = price.unwrap().matrix;
    let (cx, cy) = apply(&m, 230.0, 1450.0);
    assert!(near(cx, 230.0) && near(cy, 1450.0));
    let r = 12.5_f32.to_radians();
    let (x, y) = apply(&m, 330.0, 1450.0);
    assert!(near(x, 230.0 + 100.0 * r.cos()) && near(y, 1450.0 + 100.0 * r.sin()));
    let line = shape_items(&items)[2].matrix;
    let (lx, ly) = apply(&line, 540.0, 345.0);
    assert!(near(lx, 540.0) && near(ly, 345.0));
    assert!(near(line.b, 45.25_f32.to_radians().sin()));
}

#[test]
fn shapes_match_shape_node() {
    let items = build();
    let shapes = shape_items(&items);
    let Draw::Rect {
        rect,
        rx,
        ry,
        paint,
    } = &shapes[0].draw
    else {
        panic!("rect");
    };
    assert_eq!(
        *rect,
        Rect {
            x: 0.0,
            y: 1700.0,
            w: 1080.0,
            h: 220.0
        }
    );
    assert_eq!((*rx, *ry), (0.0, 0.0));
    assert_eq!((paint.fill, paint.stroke), (Some([0xE6, 0x00, 0x12]), None));
    let Draw::Ellipse {
        cx,
        cy,
        rx,
        ry,
        paint,
    } = &shapes[1].draw
    else {
        panic!("ellipse");
    };
    assert_eq!((*cx, *cy, *rx, *ry), (880.0, 1580.0, 80.0, 80.0));
    let black = Stroke {
        color: [0, 0, 0],
        width: 4.0,
    };
    assert_eq!((paint.fill, paint.stroke), (None, Some(black)));
    let Draw::Line { x1, y1, x2, y2, .. } = &shapes[2].draw else {
        panic!("line");
    };
    assert_eq!((*x1, *y1, *x2, *y2), (90.0, 345.0, 990.0, 345.0));
    let Draw::Path { segs, paint } = &shapes[3].draw else {
        panic!("path");
    };
    use PathSeg::*;
    assert_eq!(
        *segs,
        [
            MoveTo(0.0, 0.0),
            LineTo(100.0, 0.0),
            LineTo(50.0, 100.0),
            Close
        ]
    );
    assert_eq!(paint.fill, Some([0xFF, 0xCC, 0x00]));
    let m = Matrix {
        e: 100.0,
        f: 1600.0,
        ..Matrix::IDENTITY
    };
    assert_eq!(shapes[3].matrix, m);
}

#[test]
fn rotated_path_is_rotate_then_translate() {
    let (mut d, l) = design();
    d.elements[7].rotation = 90.0;
    let items = scene::build(&d, &l).unwrap().items;
    let m = items.last().unwrap().matrix;
    let (x, y) = apply(&m, 0.0, 0.0);
    assert!(near(x, 200.0) && near(y, 1600.0), "{x} {y}");
    let (x, y) = apply(&m, 50.0, 50.0);
    assert!(near(x, 150.0) && near(y, 1650.0), "{x} {y}");
}

#[test]
fn rect_radius_clamps_to_half_box_and_zero_stroke_is_none() {
    let (mut d, l) = design();
    if let ElementKind::Shape(s) = &mut d.elements[4].kind {
        s.geom = Geom::Rect { radius: 500 };
        s.stroke = Some(popeditor_core::Stroke {
            color: "#000000".into(),
            width: 0,
        });
    }
    let items = scene::build(&d, &l).unwrap().items;
    let Draw::Rect { rx, ry, paint, .. } = &shape_items(&items)[0].draw else {
        panic!("rect");
    };
    assert_eq!((*rx, *ry, paint.stroke), (500.0, 110.0, None));
}

#[test]
fn fit_rect_matches_preserve_aspect_ratio() {
    let bx = Rect {
        x: 0.0,
        y: 0.0,
        w: 1080.0,
        h: 1080.0,
    };
    let cover = scene::fit_rect(&Fit::Cover, bx, 2000.0, 1000.0);
    assert_eq!(
        cover,
        Rect {
            x: -540.0,
            y: 0.0,
            w: 2160.0,
            h: 1080.0
        }
    );
    let contain = scene::fit_rect(&Fit::Contain, bx, 2000.0, 1000.0);
    assert_eq!(
        contain,
        Rect {
            x: 0.0,
            y: 270.0,
            w: 1080.0,
            h: 540.0
        }
    );
    assert_eq!(scene::fit_rect(&Fit::Fill, bx, 2000.0, 1000.0), bx);
    let logo = Rect {
        x: 40.0,
        y: 40.0,
        w: 200.0,
        h: 80.0,
    };
    let got = scene::fit_rect(&Fit::Contain, logo, 100.0, 100.0);
    assert_eq!(
        got,
        Rect {
            x: 100.0,
            y: 40.0,
            w: 80.0,
            h: 80.0
        }
    );
}

#[test]
fn empty_image_slot_and_ai_note_are_not_drawn() {
    let (mut d, l) = design();
    let before = format!("{:?}", scene::build(&d, &l).unwrap());
    for el in &mut d.elements {
        if let ElementKind::Image(i) = &mut el.kind {
            i.ai_note = Some("AI에 전할 설명 고유문구 7f3a".into());
        }
    }
    let after = format!("{:?}", scene::build(&d, &l).unwrap());
    assert_eq!(before, after);
    if let ElementKind::Image(i) = &mut d.elements[1].kind {
        i.src = None;
    }
    let images = scene::build(&d, &l).unwrap().items;
    let count = images
        .iter()
        .filter(|i| matches!(i.draw, Draw::Image { .. }));
    assert_eq!(count.count(), 1);
}

fn path_result(d: &str) -> Result<Vec<PathSeg>, SceneError> {
    let (mut design, l) = design();
    if let ElementKind::Shape(s) = &mut design.elements[7].kind {
        s.geom = Geom::Path { d: d.to_owned() };
    }
    let items = scene::build(&design, &l)?.items;
    match items.into_iter().last().map(|i| i.draw) {
        Some(Draw::Path { segs, .. }) => Ok(segs),
        _ => panic!("path"),
    }
}

#[test]
fn relative_and_arc_paths_become_absolute_segments() {
    use PathSeg::*;
    let segs = path_result("m10 10 l5 0 h5 v5 z").unwrap();
    assert_eq!(
        segs,
        [
            MoveTo(10.0, 10.0),
            LineTo(15.0, 10.0),
            LineTo(20.0, 10.0),
            LineTo(20.0, 15.0),
            Close
        ]
    );
    let arc = path_result("M0 0 A10 10 0 0 1 20 0").unwrap();
    assert!(matches!(arc.last(), Some(CubicTo(.., x, y)) if near(*x, 20.0) && near(*y, 0.0)));
}

#[test]
fn bad_path_d_is_rejected() {
    for d in ["L0 0", "M0 0 L", "M0 0 Q 1", "hello", "M 0 0 L 1e400 0"] {
        let err = path_result(d).unwrap_err();
        assert!(
            matches!(&err, SceneError::BadPath { id, .. } if id == "fedcba98"),
            "{d}: {err:?}"
        );
    }
    let huge = path_result("M0 0 L1e39 0").unwrap_err();
    assert!(matches!(
        huge,
        SceneError::BadPath {
            err: PathError::OutOfRange,
            ..
        }
    ));
}

#[test]
fn missing_layout_mismatched_text_and_bad_color_are_errors() {
    let (d, mut l) = design();
    l.remove("a1b2c3d4");
    let no = scene::build(&d, &l).unwrap_err();
    assert_eq!(
        no,
        SceneError::NoLayout {
            id: "a1b2c3d4".into()
        }
    );

    let (mut d, l) = design();
    if let ElementKind::Text(t) = &mut d.elements[3].kind {
        t.text = "짧음".into();
    }
    let mismatch = scene::build(&d, &l).unwrap_err();
    assert_eq!(
        mismatch,
        SceneError::LayoutMismatch {
            id: "c0ffee01".into()
        }
    );

    let (mut d, l) = design();
    d.canvas.background = "#GGGGGG".into();
    let bad = scene::build(&d, &l).unwrap_err();
    assert_eq!(
        bad,
        SceneError::BadColor {
            id: "canvas".into()
        }
    );
}
