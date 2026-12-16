//! pdf: basic.json(1080×1920 @72dpi) → 381×677.3mm 페이지·한글 텍스트 추출(ToUnicode)·폰트 서브셋 포함·사진 원본
//! 해상도·SVG 로고 벡터(T9.2), 업로드 TTF 포함(T11.2), 포함 금지 폰트 윤곽선 + 목록, 페이지 mm 상한 거부.

use pdf_extract::{Dictionary, Document, Object};
use popeditor_core::{Design, ElementKind, Fit};
use popeditor_render::image_src::{ImageSrc, Rgba};
use popeditor_render::pdf::{self, Pdf, PdfError, PdfFont};
use popeditor_render::scene::{
    self, Draw, GlyphRun, Item, Matrix, Paint, PlacedGlyph, Rect, Scene, Stroke,
};
use popeditor_render::{layout, Align, FontKey, FontSet, TextInput, TextLayout};
use std::collections::HashMap;

const BASIC: &str = include_str!("../../../../shared/fixtures/design/v1/basic.json");
/// limits.json `pdfPageMaxMm` 과 같은 값(호출부가 넘김).
const MAX_MM: u32 = 5080;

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

fn key(family: &str, weight: u16) -> FontKey {
    FontKey {
        family: family.to_owned(),
        weight,
    }
}

/// 내장 폰트 전부, `restricted` 키만 포함 금지.
fn fonts(restricted: Option<&FontKey>) -> Vec<PdfFont<'static>> {
    let font = |&(f, w, bytes): &(&str, u16, &'static [u8])| PdfFont {
        key: key(f, w),
        bytes,
        embeddable: restricted != Some(&key(f, w)),
    };
    BUILTIN.iter().map(font).collect()
}

fn svg(text: &str) -> ImageSrc {
    let tree = usvg::Tree::from_str(text, &usvg::Options::default()).unwrap();
    ImageSrc::Svg(Box::new(tree))
}

/// 가로·세로 그러데이션 원본(cover 로 1080 상자에 키워 그림 — PDF 에는 원본 크기 그대로).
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

/// basic.json 장면(사진 400×300·SVG 로고·글자 둘·도형) + 이미지 표.
fn basic() -> (Scene, HashMap<String, ImageSrc>) {
    let mut d: Design = serde_json::from_str(BASIC).unwrap();
    if let ElementKind::Image(i) = &mut d.elements[1].kind {
        i.src = Some("logo.svg".to_owned());
    }
    let mut set = FontSet::default();
    for (f, w, b) in BUILTIN {
        set.insert(f, w, b);
    }
    let mut layouts: HashMap<String, TextLayout> = HashMap::new();
    for el in &d.elements {
        if let ElementKind::Text(t) = &el.kind {
            let input = TextInput {
                content: t.text.clone(),
                family: t.font.family.clone(),
                weight: t.font.weight,
                size: t.size as f32,
                line_height: t.line_height as f32,
                width: el.w as f32,
                align: Align::Left,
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
    (scene::build(&d, &layouts).unwrap(), images)
}

fn render(s: &Scene, fonts: &[PdfFont], images: &HashMap<String, ImageSrc>) -> Pdf {
    pdf::write(s, fonts, images, (s.width, s.height), 72, MAX_MM).unwrap()
}

fn dicts(doc: &Document) -> impl Iterator<Item = &Dictionary> {
    doc.objects.values().filter_map(|o| match o {
        Object::Dictionary(d) => Some(d),
        Object::Stream(s) => Some(&s.dict),
        _ => None,
    })
}

/// (FontName, 폰트 파일 키) — FontDescriptor 에 FontFile2(TrueType)·FontFile3(CFF) 이 있는 것.
fn embedded_fonts(doc: &Document) -> Vec<(String, &'static str)> {
    let file = |d: &Dictionary| {
        ["FontFile2", "FontFile3"]
            .into_iter()
            .find(|k| d.has(k.as_bytes()))
    };
    dicts(doc)
        .filter_map(|d| {
            let name = d.get(b"FontName").and_then(|n| n.as_name()).ok()?;
            Some((String::from_utf8_lossy(name).into_owned(), file(d)?))
        })
        .collect()
}

/// 이미지 XObject 의 (Width, Height).
fn images_in(doc: &Document) -> Vec<(i64, i64)> {
    let image =
        |d: &&Dictionary| d.get(b"Subtype").and_then(|s| s.as_name()).ok() == Some(b"Image");
    let wh = |d: &Dictionary| {
        let n = |k: &[u8]| d.get(k).and_then(|o| o.as_i64()).unwrap();
        (n(b"Width"), n(b"Height"))
    };
    dicts(doc).filter(image).map(wh).collect()
}

/// 페이지 MediaBox 의 가로·세로(mm, 0.1 단위 반올림).
fn page_mm(doc: &Document) -> (f32, f32) {
    let pages = doc.get_pages();
    let page = doc.get_dictionary(pages[&1]).unwrap();
    let media = page.get(b"MediaBox").and_then(|o| o.as_array()).unwrap();
    let pt: Vec<f32> = media.iter().map(|o| o.as_float().unwrap()).collect();
    let mm = |v: f32| (v / 72.0 * 25.4 * 10.0).round() / 10.0;
    (mm(pt[2] - pt[0]), mm(pt[3] - pt[1]))
}

fn text_of(bytes: &[u8]) -> String {
    pdf_extract::extract_text_from_mem(bytes).unwrap()
}

#[test]
fn t9_2_page_mm_text_and_subset_fonts() {
    let (s, images) = basic();
    let out = render(&s, &fonts(None), &images);
    let doc = Document::load_mem(&out.bytes).unwrap();
    assert_eq!(doc.get_pages().len(), 1);
    assert_eq!(page_mm(&doc), (381.0, 677.3));
    let text = text_of(&out.bytes);
    assert!(text.contains("봄 시즌 세일"), "{text:?}");
    assert!(text.contains("29,900원"), "{text:?}");
    // 서브셋: 이름 앞 6자 태그 + "+", 내장 OTF 는 CFF(FontFile3). 원본 합계 수 MB 보다 훨씬 작다.
    let names = embedded_fonts(&doc);
    for want in ["Pretendard-Bold", "Pretendard-Regular"] {
        let hit = names.iter().find(|(n, _)| n.ends_with(&format!("+{want}")));
        assert_eq!(hit.map(|(_, f)| *f), Some("FontFile3"), "{names:?}");
    }
    assert!(out.bytes.len() < 1 << 20, "pdf bytes={}", out.bytes.len());
    assert!(out.outlined.is_empty());
}

#[test]
fn t9_2_raster_image_is_original_size_and_svg_is_vector() {
    let (s, images) = basic();
    let out = render(&s, &fonts(None), &images);
    let doc = Document::load_mem(&out.bytes).unwrap();
    // 사진(400×300, 1080 상자에 키워 그림)만 이미지 — SVG 로고는 이미지가 아니다.
    assert_eq!(images_in(&doc), [(400, 300)]);
    // SVG 만 있는 장면: 이미지 0개, 로고 원의 곡선(c 연산자)이 벡터로 들어 있다.
    let logo = Draw::Image {
        src: "logo.svg".to_owned(),
        rect: Rect {
            x: 40.0,
            y: 40.0,
            w: 200.0,
            h: 80.0,
        },
        fit: Fit::Contain,
    };
    let only = scene_of(vec![logo]);
    let out = render(&only, &[], &images);
    let doc = Document::load_mem(&out.bytes).unwrap();
    assert!(images_in(&doc).is_empty());
    let curves = doc
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .any(|st| {
            let body = st
                .decompressed_content()
                .unwrap_or_else(|_| st.content.clone());
            body.windows(3).any(|w| w == b" c\n")
        });
    assert!(curves, "SVG 원이 곡선 경로로 없음");
}

#[test]
fn restricted_font_is_outlined_and_listed() {
    let (s, images) = basic();
    let regular = key("Pretendard", 400);
    let out = render(&s, &fonts(Some(&regular)), &images);
    assert_eq!(out.outlined, [regular]);
    let doc = Document::load_mem(&out.bytes).unwrap();
    let names = embedded_fonts(&doc);
    assert!(
        !names.iter().any(|(n, _)| n.contains("Pretendard-Regular")),
        "{names:?}"
    );
    assert!(
        names.iter().any(|(n, _)| n.contains("Pretendard-Bold")),
        "{names:?}"
    );
    // 윤곽선 런은 글자로 추출되지 않고, 포함한 폰트의 글자는 그대로 나온다.
    let text = text_of(&out.bytes);
    assert!(!text.contains("29,900"), "{text:?}");
    assert!(text.contains("봄 시즌 세일"), "{text:?}");
}

#[test]
fn t11_2_uploaded_ttf_is_embedded_as_truetype_subset() {
    let ttf = tiny_ttf();
    let up = key("pf-0123456789ab", 400);
    let glyph = |id, cluster, x| PlacedGlyph {
        id,
        cluster,
        x,
        y: 200.0,
    };
    let run = Draw::Glyphs(GlyphRun {
        font: up.clone(),
        size: 100.0,
        color: [0, 0, 0],
        text: "가나".to_owned(),
        glyphs: vec![glyph(1, 0, 50.0), glyph(2, 3, 120.0)],
    });
    let fonts = [PdfFont {
        key: up,
        bytes: &ttf,
        embeddable: true,
    }];
    let out = render(&scene_of(vec![run]), &fonts, &HashMap::new());
    let doc = Document::load_mem(&out.bytes).unwrap();
    let names = embedded_fonts(&doc);
    assert!(names.iter().any(|(_, f)| *f == "FontFile2"), "{names:?}");
    let text = text_of(&out.bytes);
    assert!(text.contains("가나"), "{text:?}");
}

#[test]
fn page_over_max_mm_is_rejected() {
    let (s, images) = basic();
    let f = fonts(None);
    let write = |dpi, max_mm| pdf::write(&s, &f, &images, (1080, 1920), dpi, max_mm);
    // 긴 변 1920px @72dpi = 677.33mm.
    assert_eq!(
        write(72, 677).unwrap_err(),
        PdfError::PageTooLarge {
            dpi: 72,
            max_mm: 677
        }
    );
    assert!(write(72, 678).is_ok());
    assert!(matches!(
        write(0, MAX_MM),
        Err(PdfError::PageTooLarge { .. })
    ));
    let zero = pdf::write(&s, &f, &images, (0, 1920), 72, MAX_MM);
    assert!(matches!(zero, Err(PdfError::BadSize { .. })));
}

#[test]
fn bad_inputs_are_errors() {
    let (s, images) = basic();
    let missing = pdf::write(&s, &[], &images, (1080, 1920), 72, MAX_MM);
    assert!(matches!(missing, Err(PdfError::NoFont(_))));
    let no_images = pdf::write(&s, &fonts(None), &HashMap::new(), (1080, 1920), 72, MAX_MM);
    assert!(matches!(no_images, Err(PdfError::NoImage { .. })));
    let mut broken = images;
    for img in broken.values_mut() {
        if let ImageSrc::Raster(r) = img {
            r.pixels.pop();
        }
    }
    let short = pdf::write(&s, &fonts(None), &broken, (1080, 1920), 72, MAX_MM);
    assert!(matches!(short, Err(PdfError::BrokenImage { .. })));
    // cluster 가 글자 경계가 아님(한글 3바이트 가운데) → 패닉 없이 오류.
    let mut s = s;
    let run = s.items.iter_mut().find_map(|i| match &mut i.draw {
        Draw::Glyphs(r) => Some(r),
        _ => None,
    });
    run.unwrap().glyphs[0].cluster = 1;
    let bad = pdf::write(&s, &fonts(None), &basic().1, (1080, 1920), 72, MAX_MM);
    assert!(matches!(bad, Err(PdfError::BadCluster { .. })));
}

#[test]
fn non_finite_matrix_size_or_stroke_is_bad_size() {
    // 폰트·이미지를 보기 전에 거부한다(빈 폰트 목록이어도 BadSize).
    let run = |size| {
        Draw::Glyphs(GlyphRun {
            font: key("Pretendard", 400),
            size,
            color: [0; 3],
            text: "a".to_owned(),
            glyphs: Vec::new(),
        })
    };
    let ring = |width| Draw::Ellipse {
        cx: 50.0,
        cy: 50.0,
        rx: 10.0,
        ry: 10.0,
        paint: Paint {
            fill: None,
            stroke: Some(Stroke {
                color: [0; 3],
                width,
            }),
        },
    };
    let mut nan = scene_of(vec![]);
    nan.items[0].matrix.e = f32::NAN;
    let mut inf = scene_of(vec![]);
    inf.items[0].matrix.a = f32::INFINITY;
    let cases = [
        nan,
        inf,
        scene_of(vec![run(0.0)]),
        scene_of(vec![run(f32::INFINITY)]),
        scene_of(vec![ring(f32::NAN)]),
    ];
    for (n, s) in cases.iter().enumerate() {
        let out = pdf::write(s, &[], &HashMap::new(), (1080, 1920), 72, MAX_MM);
        assert!(matches!(out, Err(PdfError::BadSize { .. })), "case {n}");
    }
}

/// 흰 배경 1080×1920 위에 항목들.
fn scene_of(draws: Vec<Draw>) -> Scene {
    let bg = Draw::Rect {
        rect: Rect {
            x: 0.0,
            y: 0.0,
            w: 1080.0,
            h: 1920.0,
        },
        rx: 0.0,
        ry: 0.0,
        paint: Paint {
            fill: Some([255, 255, 255]),
            stroke: None,
        },
    };
    let item = |draw| Item {
        matrix: Matrix::IDENTITY,
        draw,
    };
    Scene {
        width: 1080,
        height: 1920,
        items: std::iter::once(bg).chain(draws).map(item).collect(),
    }
}

/// 업로드 TTF 대역: 글리프 3개(0 = 빈 .notdef, 1·2 = 같은 사각형 윤곽)뿐인 최소 TrueType(glyf·loca) 폰트.
fn tiny_ttf() -> Vec<u8> {
    let be =
        |xs: &[i32]| -> Vec<u8> { xs.iter().flat_map(|&x| (x as u16).to_be_bytes()).collect() };
    // 윤곽 1개·점 4개(곡선 밖 점, 좌표는 i16 델타): (100,0) (100,700) (600,700) (600,0).
    let mut square = be(&[1, 100, 0, 600, 700, 3, 0]);
    square.extend([1u8; 4]);
    square.extend(be(&[100, 0, 500, 0, 0, 700, 0, -700]));
    let glyf = [square.clone(), square].concat();
    let head = be(&[
        1, 0, 1, 0, 0, 0, 0x5F0F, 0x3CF5, 0, 1000, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 600, 700, 0, 8, 2,
        0, 0,
    ]);
    let hhea = be(&[
        1, 0, 800, -200, 0, 700, 0, 0, 600, 1, 0, 0, 0, 0, 0, 0, 0, 3,
    ]);
    let maxp = be(&[1, 0, 3, 4, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0]);
    let hmtx = be(&[500, 0, 700, 100, 700, 100]);
    let half = glyf.len() as i32 / 2;
    let loca = be(&[0, 0, half / 2, half]);
    let tables = [
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca),
        (b"maxp", maxp),
    ];
    let mut out = be(&[1, 0, tables.len() as i32, 64, 2, 32]);
    let mut offset = out.len() + 16 * tables.len();
    let mut body = Vec::new();
    for (tag, data) in &tables {
        out.extend(*tag);
        out.extend([0u8; 4]);
        out.extend((offset as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        let padded = data.len().next_multiple_of(4);
        body.extend(data);
        body.resize(body.len() + padded - data.len(), 0);
        offset += padded;
    }
    out.extend(body);
    out
}
