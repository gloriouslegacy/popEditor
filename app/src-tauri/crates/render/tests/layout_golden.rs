//! 줄바꿈 골든(render.md R2). 기대값 = app/shared/fixtures/layout/<이름>.json, 소수 0.01 반올림 비교.
//! 갱신은 `UPDATE_GOLDEN=1 cargo test -p popeditor-render --test layout_golden` 일 때만.

use popeditor_render::{layout, Align, FontKey, FontSet, LayoutError, TextInput, TextLayout};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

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

fn fonts() -> FontSet<'static> {
    let mut set = FontSet::default();
    for (family, weight, data) in BUILTIN {
        set.insert(family, weight, data);
    }
    set
}

fn input(content: &str, width: f32, align: Align, line_height: f32) -> TextInput {
    TextInput {
        content: content.to_owned(),
        family: "Pretendard".to_owned(),
        weight: 400,
        size: 24.0,
        line_height,
        width,
        align,
    }
}

fn run(i: &TextInput) -> TextLayout {
    layout(i, &fonts()).expect("layout")
}

fn line_texts<'a>(i: &'a TextInput, l: &TextLayout) -> Vec<&'a str> {
    let ranges = l.lines.iter().map(|line| line.text_range.clone());
    ranges.map(|r| &i.content[r]).collect()
}

/// 정수가 아닌 수를 0.01 로 반올림(플랫폼 간 미세 오차 흡수).
fn rounded(v: Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.into_iter().map(rounded).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, rounded(v))).collect()),
        Value::Number(n) if !n.is_u64() && !n.is_i64() => {
            json!((n.as_f64().expect("f64") * 100.0).round() / 100.0)
        }
        other => other,
    }
}

fn golden(name: &str, i: &TextInput) -> TextLayout {
    let l = run(i);
    let actual = rounded(json!({ "input": i, "layout": l }));
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../shared/fixtures/layout");
    let path = dir.join(format!("{name}.json"));
    if std::env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
        let text = serde_json::to_string_pretty(&actual).expect("json") + "\n";
        std::fs::write(&path, text).expect("write golden");
    }
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{name}: golden {e} (UPDATE_GOLDEN=1 로 생성)"));
    let expected: Value = serde_json::from_str(&text).expect("golden json");
    let hint = "golden mismatch (의도한 변경이면 UPDATE_GOLDEN=1)";
    assert_eq!(rounded(expected), actual, "{name}: {hint}");
    l
}

#[test]
fn ko_sentence_breaks_at_words() {
    let text = "오늘 하루도 행복한 일만 가득하길 바랍니다";
    let i = input(text, 150.0, Align::Left, 1.2);
    let l = golden("ko_narrow", &i);
    let lines = line_texts(&i, &l);
    let words: Vec<&str> = lines.iter().flat_map(|t| t.split(' ')).collect();
    let expected: Vec<&str> = i.content.split(' ').collect();
    assert_eq!(words, expected, "어절이 쪼개지지 않는다");
    assert!(l.lines.len() > 1);
}

#[test]
fn long_word_breaks_at_graphemes() {
    let i = input("가나다라마바사아자차카타파하", 100.0, Align::Left, 1.2);
    let l = golden("ko_long_word", &i);
    assert!(l.lines.len() > 1);
    assert!(l.lines.iter().all(|line| line.width <= 100.0));
}

#[test]
fn mixed_ko_en() {
    let text = "Hello 세계, popEditor로 만든 포스터 2026년";
    let i = input(text, 160.0, Align::Left, 1.2);
    let l = golden("mixed_ko_en", &i);
    assert!(!l.fallback);
}

#[test]
fn newline_is_hard_break() {
    let i = input("첫 줄\n둘째 줄\n\n넷째", 500.0, Align::Left, 1.2);
    let l = golden("newline", &i);
    assert_eq!(line_texts(&i, &l), ["첫 줄", "둘째 줄", "", "넷째"]);
}

#[test]
fn trailing_spaces_excluded() {
    let i = input("안녕하세요     반갑습니다", 150.0, Align::Right, 1.2);
    let l = golden("trailing_space", &i);
    assert_eq!(line_texts(&i, &l), ["안녕하세요", "반갑습니다"]);
    let first = &l.lines[0];
    let right = first.x + first.width;
    assert!((right - 150.0).abs() < 0.01, "오른쪽 끝 = 상자 폭");
}

#[test]
fn center_and_right_align() {
    let c = input("가운데 정렬", 300.0, Align::Center, 1.2);
    let r = input("가운데 정렬", 300.0, Align::Right, 1.2);
    let (c, r) = (golden("align_center", &c), golden("align_right", &r));
    let w = c.lines[0].width;
    assert!((c.lines[0].x - (300.0 - w) / 2.0).abs() < 0.01);
    assert!((r.lines[0].x - (300.0 - w)).abs() < 0.01);
}

#[test]
fn line_height_baselines() {
    for (name, lh) in [("line_height_1_2", 1.2), ("line_height_1_5", 1.5)] {
        let l = golden(name, &input("첫째 줄\n둘째 줄", 300.0, Align::Left, lh));
        let step = l.lines[1].baseline_y - l.lines[0].baseline_y;
        assert!((step - lh * 24.0).abs() < 0.01, "{name}: 기준선 간격");
        assert!((l.content_height - 2.0 * lh * 24.0).abs() < 0.01);
    }
}

#[test]
fn han_and_emoji_fall_back() {
    let i = input("漢字 테스트 😀", 500.0, Align::Left, 1.2);
    let l = golden("fallback_han_emoji", &i);
    assert!(l.fallback);
    let runs = &l.lines[0].runs;
    let fonts: Vec<&str> = runs.iter().map(|r| r.font.family.as_str()).collect();
    assert!(fonts.contains(&"Noto Sans KR"), "한자 런: {fonts:?}");
    let emoji = runs.last().and_then(|r| r.glyphs.last()).expect("glyph");
    assert_eq!(emoji.id, 0, "이모지는 .notdef");
}

#[test]
fn missing_family_uses_pretendard_nearest_weight() {
    let mut i = input("가나다", 300.0, Align::Left, 1.2);
    i.family = "BrandSans".to_owned();
    i.weight = 600;
    let l = golden("missing_family", &i);
    assert!(l.fallback);
    let font = &l.lines[0].runs[0].font;
    assert_eq!((font.family.as_str(), font.weight), ("Pretendard", 500));
}

#[test]
fn hangul_stand_in_is_alphabetic() {
    use unicode_linebreak::{break_property, BreakClass};
    assert_eq!(break_property(0x0800), BreakClass::Alphabetic);
}

#[test]
fn kerning_and_ligatures_are_applied() {
    let width = |s: &str| run(&input(s, 500.0, Align::Left, 1.2)).lines[0].width;
    let (pair, a, v) = (width("AV"), width("A"), width("V"));
    assert!(pair < a + v, "AV={pair} A+V={}", a + v);
    // Pretendard 에는 liga 가 없어 liga 가 있는 Noto Sans KR 로 본다.
    let mut fi = input("fi", 500.0, Align::Left, 1.2);
    fi.family = "Noto Sans KR".to_owned();
    assert_eq!(run(&fi).lines[0].runs[0].glyphs.len(), 1, "fi 합자");
}

#[test]
fn out_of_range_input_is_rejected() {
    // (size, width, line_height)
    let cases = [
        (f32::NAN, 100.0, 1.2),
        (0.0, 100.0, 1.2),
        (-1.0, 100.0, 1.2),
        (f32::INFINITY, 100.0, 1.2),
        (24.0, -1.0, 1.2),
        (24.0, f32::NAN, 1.2),
        (24.0, 100.0, 0.0),
    ];
    for (size, width, line_height) in cases {
        let mut i = input("가", width, Align::Left, line_height);
        i.size = size;
        let (res, case) = (layout(&i, &fonts()), (size, width, line_height));
        assert_eq!(res, Err(LayoutError::InvalidInput), "{case:?}");
    }
}

#[test]
fn empty_font_set_is_no_font() {
    let i = input("가", 100.0, Align::Left, 1.2);
    let key = FontKey {
        family: "Pretendard".to_owned(),
        weight: 400,
    };
    let res = layout(&i, &FontSet::default());
    assert_eq!(res, Err(LayoutError::NoFont(key)));
}

#[test]
fn garbage_bytes_are_broken_font() {
    let mut set = FontSet::default();
    set.insert("Pretendard", 400, b"not a font at all");
    let i = input("가", 100.0, Align::Left, 1.2);
    let res = layout(&i, &set);
    assert!(matches!(res, Err(LayoutError::BrokenFont(k)) if k.family == "Pretendard"));
}

#[test]
fn empty_content_is_one_empty_line() {
    let l = run(&input("", 100.0, Align::Left, 1.2));
    assert_eq!(l.lines.len(), 1);
    assert_eq!(l.lines[0].text_range, 0..0);
    assert!(!l.fallback);
}

#[test]
fn empty_content_with_missing_family_is_not_fallback() {
    let mut i = input("", 100.0, Align::Left, 1.2);
    i.family = "BrandSans".to_owned();
    assert!(!run(&i).fallback);
}

#[test]
fn zero_width_puts_each_grapheme_on_its_own_line() {
    let i = input("가나 다", 0.0, Align::Left, 1.2);
    let l = run(&i);
    assert_eq!(line_texts(&i, &l), ["가", "나", "다"]);
}

#[test]
fn leading_bom_is_not_fallback() {
    assert!(!run(&input("\u{FEFF}가나다", 300.0, Align::Left, 1.2)).fallback);
}

#[test]
fn trailing_nbsp_and_ideographic_space_keep_width() {
    let plain = run(&input("가나", 500.0, Align::Left, 1.2)).lines[0].width;
    for text in ["가나\u{00A0}", "가나\u{3000}"] {
        let i = input(text, 500.0, Align::Left, 1.2);
        let l = run(&i);
        assert_eq!(line_texts(&i, &l), [text]);
        assert!(l.lines[0].width > plain, "{text:?}: 폭에 남는다");
    }
}

#[test]
fn long_paragraph_under_one_second() {
    let text = "가나다 라마바사 Hello world 漢字 popEditor 포스터 ".repeat(100);
    let started = Instant::now();
    let l = run(&input(&text, 300.0, Align::Left, 1.5));
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(1), "elapsed {elapsed:?}");
    assert!(l.lines.len() > 50);
}
