//! 렌더 스파이크(E10b, render.md R1·R4): layout 결과(글리프 런) → PNG(tiny-skia)·PDF(krilla).
//! 제품 API 가 아니다 — 단계 4~6 의 raster·pdf 를 만들기 전에 막히는 점을 확인한다.
//! 결과는 CARGO_TARGET_TMPDIR 에 쓰고, `SPIKE_OUT=<dir>` 이면 그 폴더에도 저장한다(레포에 커밋 안 함).

use krilla::color::rgb;
use krilla::geom::{
    PathBuilder as PdfPathBuilder, Point, Rect as PdfRect, Transform as PdfTransform,
};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::Document;
use popeditor_render::{layout, Align, FontKey, FontSet, Run, TextInput, TextLayout};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};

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

const W: u32 = 1080;
const H: u32 = 1920;
/// R4: 페이지 pt = px × 72/DPI. 프리셋 기본 DPI 72(F3).
const DPI: f32 = 72.0;
const CANVAS: [u8; 3] = [255, 255, 255];
const PANEL: [u8; 3] = [255, 227, 236];
/// 배경 사각형 x, y, w, h(px).
const PANEL_RECT: [f32; 4] = [60.0, 160.0, 960.0, 1600.0];
/// Pretendard 에 없어 Noto Sans KR 로 대체되는 한자.
const HANJA: char = '春';

/// 캔버스에 놓인 텍스트 요소(요소 좌표 x·y + 레이아웃).
struct Elem {
    input: TextInput,
    x: f32,
    y: f32,
    color: [u8; 3],
    layout: TextLayout,
}

fn font_data(key: &FontKey) -> &'static [u8] {
    let same = |(f, w, _): &&(&str, u16, &[u8])| *f == key.family && *w == key.weight;
    BUILTIN.iter().find(same).expect("builtin font").2
}

fn scene() -> Vec<Elem> {
    let mut fonts = FontSet::default();
    for (family, weight, data) in BUILTIN {
        fonts.insert(family, weight, data);
    }
    let elem = |content: &str, weight, size, align, y, color| {
        let input = TextInput {
            content: content.to_owned(),
            family: "Pretendard".to_owned(),
            weight,
            size,
            line_height: 1.4,
            width: 900.0,
            align,
        };
        let layout = layout(&input, &fonts).expect("layout");
        Elem {
            input,
            x: 90.0,
            y,
            color,
            layout,
        }
    };
    let title = "봄 세일 최대 50%";
    let body = "봄맞이 Spring Sale 기간 동안 전 품목 할인! 매장 방문 시 사은품 증정, 春 한정 쿠폰도 드려요.";
    vec![
        elem(title, 900, 120.0, Align::Center, 320.0, [208, 28, 75]),
        elem(body, 400, 48.0, Align::Left, 760.0, [34, 34, 34]),
    ]
}

/// 런마다 (시작 x, 기준선 y, 런) — 캔버스 px.
fn placed_runs(e: &Elem) -> Vec<(f32, f32, &Run)> {
    let mut out = Vec::new();
    for line in &e.layout.lines {
        let mut x = e.x + line.x;
        for run in &line.runs {
            out.push((x, e.y + line.baseline_y, run));
            x += run.width;
        }
    }
    out
}

/// 글리프 윤곽(폰트 단위, y 위쪽) → 캔버스 px(y 아래쪽).
struct Outline<'a> {
    pb: &'a mut PathBuilder,
    x: f32,
    y: f32,
    s: f32,
}

impl Outline<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.s, self.y - y * self.s)
    }
}

impl ttf_parser::OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.p(x, y);
        self.pb.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.p(x, y);
        self.pb.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.p(x1, y1), self.p(x, y));
        self.pb.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.pb.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

fn paint(c: [u8; 3]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], 255);
    p.anti_alias = true;
    p
}

fn render_png(scene: &[Elem]) -> Pixmap {
    let mut pix = Pixmap::new(W, H).expect("pixmap");
    pix.fill(Color::from_rgba8(CANVAS[0], CANVAS[1], CANVAS[2], 255));
    let [x, y, w, h] = PANEL_RECT;
    let rect = Rect::from_xywh(x, y, w, h).expect("panel rect");
    pix.fill_rect(rect, &paint(PANEL), Transform::identity(), None);
    for e in scene {
        let mut pb = PathBuilder::new();
        for (x, baseline, run) in placed_runs(e) {
            let face = ttf_parser::Face::parse(font_data(&run.font), 0).expect("face");
            let s = e.input.size / f32::from(face.units_per_em());
            let mut pen = x;
            for g in &run.glyphs {
                let (x, y) = (pen + g.x_offset, baseline - g.y_offset);
                let id = ttf_parser::GlyphId(u16::try_from(g.id).expect("glyph id"));
                let mut o = Outline {
                    pb: &mut pb,
                    x,
                    y,
                    s,
                };
                // 공백 등 윤곽 없는 글리프는 None — 그릴 것이 없다.
                face.outline_glyph(id, &mut o);
                pen += g.x_advance;
            }
        }
        if let Some(path) = pb.finish() {
            let p = paint(e.color);
            pix.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    }
    pix
}

fn pdf_fill(c: [u8; 3]) -> Fill {
    Fill {
        paint: rgb::Color::new(c[0], c[1], c[2]).into(),
        opacity: NormalizedF32::ONE,
        rule: Default::default(),
    }
}

fn pdf_font(cache: &mut Vec<(FontKey, Font)>, key: &FontKey) -> Font {
    if let Some((_, f)) = cache.iter().find(|(k, _)| k == key) {
        return f.clone();
    }
    let font = Font::new(font_data(key).into(), 0).expect("krilla font");
    cache.push((key.clone(), font.clone()));
    font
}

/// 런 글리프 → krilla 글리프(크기 배수 단위, text_range = 런 글자 안 클러스터 범위 → ToUnicode).
fn pdf_glyphs(run: &Run, size: f32) -> Vec<KrillaGlyph> {
    let base = run.text_range.start;
    let next = |c: usize| run.glyphs.iter().map(|n| n.cluster).find(|&n| n > c);
    let glyph = |g: &popeditor_render::Glyph| KrillaGlyph {
        glyph_id: GlyphId::new(g.id),
        text_range: g.cluster - base..next(g.cluster).unwrap_or(run.text_range.end) - base,
        x_advance: g.x_advance / size,
        x_offset: g.x_offset / size,
        y_offset: g.y_offset / size,
        y_advance: 0.0,
        location: None,
    };
    run.glyphs.iter().map(glyph).collect()
}

fn render_pdf(scene: &[Elem]) -> Vec<u8> {
    let k = 72.0 / DPI;
    let mut doc = Document::new();
    let settings = PageSettings::from_wh(W as f32 * k, H as f32 * k).expect("page size");
    let mut page = doc.start_page_with(settings);
    let mut s = page.surface();
    s.push_transform(&PdfTransform::from_scale(k, k));
    let [x, y, w, h] = PANEL_RECT;
    let mut pb = PdfPathBuilder::new();
    pb.push_rect(PdfRect::from_xywh(x, y, w, h).expect("panel rect"));
    s.set_fill(Some(pdf_fill(PANEL)));
    s.draw_path(&pb.finish().expect("panel path"));
    let mut fonts = Vec::new();
    for e in scene {
        s.set_fill(Some(pdf_fill(e.color)));
        for (x, baseline, run) in placed_runs(e) {
            let font = pdf_font(&mut fonts, &run.font);
            let text = &e.input.content[run.text_range.clone()];
            let glyphs = pdf_glyphs(run, e.input.size);
            let start = Point::from_xy(x, baseline);
            s.draw_glyphs(start, &glyphs, font, text, e.input.size, false);
        }
    }
    s.pop();
    s.finish();
    page.finish();
    doc.finish().expect("pdf finish")
}

/// 임시 폴더(+ SPIKE_OUT)에 쓰고 임시 파일 경로를 돌려준다.
fn save(name: &str, bytes: &[u8]) -> PathBuf {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&tmp, bytes).expect("write tmp");
    if let Some(dir) = std::env::var_os("SPIKE_OUT") {
        std::fs::create_dir_all(&dir).expect("create SPIKE_OUT");
        std::fs::write(PathBuf::from(dir).join(name), bytes).expect("write SPIKE_OUT");
    }
    tmp
}

fn rgb_at(pix: &Pixmap, x: u32, y: u32) -> [u8; 3] {
    let p = pix.pixel(x, y).expect("pixel in bounds");
    [p.red(), p.green(), p.blue()]
}

/// 상자 [x0, y0, x1, y1) 안에서 bg 가 아닌 픽셀 수.
fn ink(pix: &Pixmap, [x0, y0, x1, y1]: [u32; 4], bg: [u8; 3]) -> usize {
    let cells = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y)));
    cells.filter(|&(x, y)| rgb_at(pix, x, y) != bg).count()
}

/// 본문의 한자 글자 칸(진행폭 × 기준선 위 0.8em) — Noto 대체 런이어야 한다.
fn hanja_cell(e: &Elem) -> [u32; 4] {
    let at = e.input.content.find(HANJA).expect("hanja in content");
    let runs = placed_runs(e);
    let (x, baseline, run) = runs
        .into_iter()
        .find(|(_, _, r)| r.text_range.contains(&at))
        .expect("hanja run");
    assert_eq!(run.font.family, "Noto Sans KR", "hanja fallback");
    let adv = |keep: &dyn Fn(usize) -> bool| -> f32 {
        let gs = run.glyphs.iter().filter(|g| keep(g.cluster));
        gs.map(|g| g.x_advance).sum()
    };
    let x0 = x + adv(&|c| c < at);
    let x1 = x0 + adv(&|c| c == at);
    let top = baseline - e.input.size * 0.8;
    [x0 as u32, top as u32, x1.ceil() as u32, baseline as u32]
}

#[test]
fn png_from_layout_runs() {
    let scene = scene();
    assert!(scene[1].layout.fallback && (2..=3).contains(&scene[1].layout.lines.len()));
    let started = Instant::now();
    let pix = render_png(&scene);
    let render = started.elapsed();
    assert!(render < Duration::from_secs(1), "render took {render:?}");
    let png = pix.encode_png().expect("encode png");
    let path = save("spike.png", &png);
    let back = Pixmap::decode_png(&std::fs::read(path).expect("read png")).expect("decode png");
    assert_eq!((back.width(), back.height()), (W, H));
    // 바깥(캔버스)·사각형 안 빈 곳은 배경색 그대로.
    assert_eq!(rgb_at(&back, 5, 5), CANVAS);
    assert_eq!(rgb_at(&back, W - 5, H - 5), CANVAS);
    assert_eq!(rgb_at(&back, 100, 1700), PANEL);
    // 글자 영역: 제목 줄 상자, 대체 폰트(Noto) 한자 칸에 잉크가 있다.
    let title = &scene[0];
    let bottom = title.y + title.layout.content_height;
    let title_box = [90, title.y as u32, 990, bottom as u32];
    assert!(ink(&back, title_box, PANEL) > 5000, "title ink");
    assert!(ink(&back, hanja_cell(&scene[1]), PANEL) > 50, "Noto ink");
    let ms = render.as_millis();
    eprintln!("spike png: bytes={} render_ms={ms}", png.len());
}

/// 서브셋 임베드된 폰트 이름(FontDescriptor 에 FontFile2/3 이 있는 것).
fn embedded_font_names(doc: &pdf_extract::Document) -> Vec<String> {
    let dicts = doc.objects.values().filter_map(|o| o.as_dict().ok());
    let embedded = dicts.filter(|d| d.has(b"FontFile2") || d.has(b"FontFile3"));
    let names = embedded.filter_map(|d| d.get(b"FontName").and_then(|n| n.as_name()).ok());
    let lossy = |n: &[u8]| String::from_utf8_lossy(n).into_owned();
    names.map(lossy).collect()
}

#[test]
fn pdf_from_layout_runs() {
    let pdf = render_pdf(&scene());
    let path = save("spike.pdf", &pdf);
    let bytes = std::fs::read(path).expect("read pdf");
    let doc = pdf_extract::Document::load_mem(&bytes).expect("parse pdf");
    let pages = doc.get_pages();
    assert_eq!(pages.len(), 1);
    let page = doc.get_dictionary(pages[&1]).expect("page dict");
    let media = page.get(b"MediaBox").and_then(|o| o.as_array());
    let num = |o: &pdf_extract::Object| o.as_float().expect("number");
    let media: Vec<f32> = media.expect("MediaBox").iter().map(num).collect();
    let k = 72.0 / DPI;
    assert_eq!(media, [0.0, 0.0, W as f32 * k, H as f32 * k]);
    let names = embedded_font_names(&doc);
    assert!(names.iter().any(|n| n.contains("Pretendard")), "{names:?}");
    assert!(names.iter().any(|n| n.contains("Noto")), "{names:?}");
    let text = pdf_extract::extract_text_from_mem(&bytes).expect("extract text");
    assert!(text.contains("봄 세일"), "{text:?}");
    assert!(text.contains(HANJA), "{text:?}");
    // 내장 폰트 원본은 합쳐 수 MB — 서브셋이면 훨씬 작다.
    assert!(bytes.len() < 1 << 20, "pdf bytes={}", bytes.len());
    eprintln!("spike pdf: bytes={} fonts={names:?}", bytes.len());
}
