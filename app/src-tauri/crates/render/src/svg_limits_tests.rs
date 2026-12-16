use crate::{svg_clean, SvgError};
use std::time::{Duration, Instant};

fn svg(attrs: &str, body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attrs}>{body}</svg>"#)
}

fn err(text: &str) -> SvgError {
    svg_clean(text.as_bytes()).unwrap_err()
}

#[test]
fn attribute_bomb_is_err_fast() {
    let start = Instant::now();
    let bomb = svg(&" a=\"\"".repeat(2_000_000), "");
    assert!(matches!(err(&bomb), SvgError::TagTooBig { .. }));
    assert!(start.elapsed() < Duration::from_secs(1));
    let names: String = (0..257).map(|n| format!(" a{n}=\"\"")).collect();
    assert!(matches!(err(&svg(&names, "")), SvgError::TagTooBig { .. }));
    let long_name = format!(" a{}=\"\"", "x".repeat(70_000));
    assert!(matches!(
        err(&svg(&long_name, "")),
        SvgError::TagTooBig { .. }
    ));
}

#[test]
fn long_values_comments_and_quotes_in_text_are_ok() {
    let d = "M0 0L1 1".repeat(20_000);
    let fill = "#".repeat(70_000);
    let body =
        format!(r#"<!-- it's > --><path d="{d}" fill="{fill}" data-x="a>b"/><text>it's</text>"#);
    let out = timed("long_d", &svg("", &body)).unwrap();
    assert!(out.contains("it's</text>"));
    assert!(out.contains(&format!(r#"d="{d}""#)), "160KB d 가 지워짐");
    assert!(!out.contains("fill="), "64KiB 넘는 fill 은 버린다");
}

#[test]
fn use_bomb_and_cycle_are_err() {
    let mut body = String::from(r#"<rect id="l0" width="1" height="1"/>"#);
    for n in 1..8 {
        let uses = format!(r##"<use href="#l{}"/>"##, n - 1).repeat(10);
        body.push_str(&format!(r#"<g id="l{n}">{uses}</g>"#));
    }
    assert!(matches!(err(&svg("", &body)), SvgError::UseLimit));
    let cycle = svg("", r##"<g id="a"><use href="#a"/></g>"##);
    assert!(matches!(err(&cycle), SvgError::TooDeep));
    svg_clean(svg("", r##"<g id="a"/><use href="#a"/><use href="#a"/>"##).as_bytes()).unwrap();
}

#[test]
fn text_chars_times_use_instances_are_capped() {
    let text = |n: usize| format!(r#"<text id="t">a<tspan>{}</tspan></text>"#, "가".repeat(n));
    let uses = |n: usize| r##"<use href="#t"/>"##.repeat(n);
    timed("text_plain_max", &svg("", &text(199_999))).unwrap();
    timed("text_normal", &svg("", &(text(500) + &uses(5)))).unwrap();
    let r = timed("text_plain_over", &svg("", &text(200_000)));
    assert!(matches!(r, Err(SvgError::UseLimit)));
    let defs = format!("<defs>{}</defs>{}", text(3_000), uses(99));
    let r = timed("text_use_bomb", &svg("", &defs));
    assert!(matches!(r, Err(SvgError::UseLimit)));
}

fn png_bytes(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([8, 6, 0, 0, 0]);
    b
}

fn png(w: u32, h: u32) -> String {
    encode(&png_bytes(w, h))
}

fn encode(b: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3)
        .flat_map(|c| {
            let n = c
                .iter()
                .enumerate()
                .fold(0u32, |a, (i, &x)| a | u32::from(x) << (16 - 8 * i));
            (0..4).map(move |i| {
                if i <= c.len() {
                    T[(n >> (18 - 6 * i) & 63) as usize] as char
                } else {
                    '='
                }
            })
        })
        .collect()
}

#[test]
fn oversized_data_images_are_removed() {
    let jpeg = |w: u16, h: u16| {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC2, 0, 11, 8];
        b.extend(h.to_be_bytes());
        b.extend(w.to_be_bytes());
        encode(&b)
    };
    for (data, kept) in [
        (format!("png;base64,{}", png(8193, 8193)), false),
        (format!("png;base64,{}", png(8192, 8192)), true),
        (format!("jpeg;base64,{}", jpeg(9000, 9000)), false),
        (format!("jpeg;base64,{}", jpeg(640, 480)), true),
        ("png,%89PNG".to_string(), false),
    ] {
        let body = format!(r#"<image href="data:image/{data}" width="1" height="1"/>"#);
        let out = String::from_utf8(svg_clean(svg("", &body).as_bytes()).unwrap()).unwrap();
        assert_eq!(out.contains("<image"), kept, "{data} -> {out}");
        assert_eq!(out.contains(&data), kept, "{data} -> {out}");
    }
}

/// 1초 상한(디버그 빌드 포함)으로 정리하고 걸린 시간을 찍는다(`--nocapture` 로 확인).
fn timed(label: &str, text: &str) -> Result<String, SvgError> {
    let start = Instant::now();
    let result = svg_clean(text.as_bytes());
    let ms = start.elapsed().as_millis();
    println!("{label}_ms={ms}");
    assert!(start.elapsed() < Duration::from_secs(1), "{label} {ms}ms");
    result.map(|b| String::from_utf8(b).unwrap())
}

#[test]
fn doctype_internal_subset_and_quoted_gt_are_err_fast() {
    let bomb = svg(&" a=\"\"".repeat(2_000_000), "");
    let subset = format!("<!DOCTYPE svg [<!-- ' -->]>{bomb}");
    let r = timed("doctype_subset", &subset);
    assert!(matches!(r, Err(SvgError::Entity)));
    // 따옴표 안 `>` 로 선언을 일찍 끝내고 주석 표식으로 폭탄 태그를 숨기는 우회.
    let hidden = format!(r#"<!DOCTYPE svg SYSTEM "a><!--">{bomb}<text>--></text>"#);
    let r = timed("doctype_quote", &hidden);
    assert!(matches!(r, Err(SvgError::Entity)));
}

#[test]
fn repeated_unclosed_url_is_fast() {
    let urls = "url(#a ".repeat(2 * 1024 * 1024 / 7);
    let body = format!(r#"<style>rect{{fill:{urls}}}</style><rect fill="{urls}" width="1"/>"#);
    let out = timed("url_repeat", &svg("", &body)).unwrap();
    assert!(!out.contains("url(") && out.contains(r#"<rect width="1">"#));
}

#[test]
fn namespace_flood_and_deep_nesting_are_err_fast() {
    let nest = |open: &str, n: usize| svg("", &(open.repeat(n) + &"</g>".repeat(n)));
    let decls: String = (0..256).map(|n| format!(" xmlns:a{n}=\"x\"")).collect();
    let flood = nest(&format!("<g{decls}>"), 256);
    let r = timed("xmlns_flood", &flood);
    assert!(matches!(r, Err(SvgError::Namespaces)));
    let r = timed("depth_257", &nest("<g>", 256));
    assert!(matches!(r, Err(SvgError::TooDeep)));
    timed("depth_256", &nest("<g>", 255)).unwrap();
    timed("siblings", &svg("", &"<g/><g></g>".repeat(10_000))).unwrap();
}

#[test]
fn default_namespace_declarations_count_toward_cap() {
    let decls: String = (0..64).map(|n| format!(" xmlns:a{n}=\"x\"")).collect();
    let body = r#"<g xmlns = "u"/>"#.repeat(100_000);
    let r = timed("default_xmlns_flood", &svg(&decls, &body));
    assert!(matches!(r, Err(SvgError::Namespaces)));
}

#[test]
fn percent_in_use_href_is_err() {
    let body = r##"<rect id="a" width="1"/><use href="#%61"/>"##;
    let r = timed("use_percent", &svg("", body));
    assert!(matches!(r, Err(SvgError::AmbiguousRef)));
}

#[test]
fn ambiguous_references_are_err() {
    let xlink = r#"xmlns:xlink="http://www.w3.org/1999/xlink""#;
    let rects = r#"<rect id="a" width="1" height="1"/><rect id="b" width="2" height="2"/>"#;
    let use_both = format!(r##"{rects}<use xlink:href="#a" href="#b"/>"##);
    let r = timed("use_two_hrefs", &svg(xlink, &use_both));
    assert!(matches!(r, Err(SvgError::AmbiguousRef)));
    let dup = r##"<rect id="a" width="1"/><g id="a"/><use href="#a"/>"##;
    let r = timed("dup_id", &svg("", dup));
    assert!(matches!(r, Err(SvgError::AmbiguousRef)));
}

#[test]
fn data_image_count_and_pixel_totals_are_capped() {
    let image = |b64: String| {
        format!(r#"<image href="data:image/png;base64,{b64}" width="1" height="1"/>"#)
    };
    let tiny = image(png(1, 1));
    timed("images_64", &svg("", &tiny.repeat(64))).unwrap();
    let many = timed("images_65", &svg("", &tiny.repeat(65)));
    assert!(matches!(many, Err(SvgError::ImageLimit)));
    let big = image(png(8192, 8192));
    timed("pixels_4x", &svg("", &big.repeat(4))).unwrap();
    let huge = timed("pixels_5x", &svg("", &big.repeat(5)));
    assert!(matches!(huge, Err(SvgError::ImageLimit)));
}

fn filter(primitives: &str) -> String {
    let body = format!(r#"<filter id="f">{primitives}</filter><rect filter="url(#f)" width="9"/>"#);
    svg("", &body)
}

#[test]
fn costly_filters_are_err() {
    for (label, p) in [
        ("morph_radius", r#"<feMorphology radius="33"/>"#),
        ("morph_radius_y", r#"<feMorphology radius="1 40"/>"#),
        ("morph_nan", r#"<feMorphology radius="NaN"/>"#),
        ("octaves", r#"<feTurbulence numOctaves="9"/>"#),
        ("octaves_word", r#"<feTurbulence numOctaves="many"/>"#),
        ("convolve", r#"<feConvolveMatrix order="6,3"/>"#),
    ] {
        assert!(
            matches!(timed(label, &filter(p)), Err(SvgError::UseLimit)),
            "{label}"
        );
    }
    let many = r#"<feOffset dx="1"/>"#.repeat(33);
    assert!(matches!(
        timed("primitives_33", &filter(&many)),
        Err(SvgError::UseLimit)
    ));
}

#[test]
fn ordinary_filters_pass() {
    let blur = r#"<feGaussianBlur stdDeviation="4"/><feOffset dx="2" dy="2"/>"#;
    let edge = concat!(
        r#"<feMorphology radius="32 2"/><feTurbulence numOctaves="8"/>"#,
        r#"<feConvolveMatrix order="5" kernelMatrix="0"/>"#
    );
    for (label, p) in [("blur", blur.to_owned()), ("at_caps", edge.to_owned())] {
        let out = timed(label, &filter(&p)).unwrap();
        assert!(out.contains("<fe"), "{label} -> {out}");
    }
    timed(
        "primitives_32",
        &filter(&r#"<feOffset dx="1"/>"#.repeat(32)),
    )
    .unwrap();
}

#[test]
fn long_attribute_is_dropped_but_long_image_href_is_kept() {
    let mut raw = png_bytes(1, 1);
    raw.resize(60_000, 0);
    let href = format!("data:image/png;base64,{}", encode(&raw));
    let fill = "#".repeat(72_000);
    let body = format!(r#"<path fill="{fill}"/><path d="M0 1"/><image href="{href}" width="1"/>"#);
    let out = timed("long_attrs", &svg("", &body)).unwrap();
    assert!(!out.contains(&fill) && out.contains(r#"d="M0 1""#) && out.contains(&href));
}
