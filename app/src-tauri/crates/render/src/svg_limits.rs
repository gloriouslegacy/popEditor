//! svg_clean 의 파서 방어값(속성 폭탄·use 증폭·이미지 폭탄). 화면 수치 한계가 아니라 limits.json 대상이 아니다.

use crate::svg_clean::{strip_prefix_ci, SvgError, MAX_DEPTH, SVG_NS};
use roxmltree::{Document, Node, NodeId};
use std::collections::HashMap;

/// 태그 하나에서 따옴표 속성 값을 뺀 길이 상한(이름·공백으로 만든 폭탄 방어).
const MAX_TAG_BYTES: usize = 64 * 1024;
/// 태그 하나의 속성 수 상한 — 파서의 중복 속성 검사가 속성 수의 제곱 시간이다.
const MAX_TAG_ATTRS: usize = 256;
/// 문서 전체 네임스페이스 선언(`xmlns=`·`xmlns:`) 수 상한 — 파서가 요소마다 범위 안 네임스페이스를 복사한다(깊이 × 선언 수).
const MAX_XMLNS: usize = 64;
/// 속성 값 하나의 길이 상한(`<image>` href 제외). 넘는 속성은 svg_clean 이 버린다.
pub(crate) const MAX_ATTR_BYTES: usize = 64 * 1024;
/// `<use>` 를 펼쳤을 때 생기는 인스턴스 수 상한(중첩 use 의 지수 증폭 방어).
const MAX_USE_EXPANSION: u64 = 100_000;
/// 출력이 셰이핑할 글자 수 상한 — `<use>` 인스턴스마다 대상 글자를 다시 센다(글자 증폭 방어).
/// defs 안처럼 그려지지 않을 글자도 센다(거부 쪽).
const MAX_TEXT_CHARS: u64 = 200_000;
/// data: 이미지 하나의 픽셀 수 상한(8192×8192) — 디코딩 메모리 폭탄 방어.
const MAX_IMAGE_PIXELS: u64 = 8192 * 8192;
/// 문서 전체 data: 이미지 픽셀 합계·개수 상한.
const MAX_DOC_IMAGE_PIXELS: u64 = 4 * MAX_IMAGE_PIXELS;
const MAX_IMAGES: usize = 64;

/// roxmltree 가 읽기 전에 태그마다 길이·속성 수, 열린 요소 깊이, `xmlns:` 총수를 본다.
/// 주석·CDATA·처리 명령은 XML 규칙대로 끝 표식까지 건너뛴다(따옴표 무시).
/// `<!DOCTYPE` 같은 선언은 첫 `>` 까지 — 내부 서브셋(`[`)이나 따옴표 안 `>` 는 거부한다(Entity).
pub(crate) fn prescan(text: &str) -> Result<(), SvgError> {
    let b = text.as_bytes();
    let (mut i, mut depth, mut xmlns) = (0, 0usize, 0);
    while let Some(off) = text[i..].find('<') {
        let start = i + off;
        let rest = &text[start..];
        let skip = [
            ("<!--", "-->"),
            ("<![CDATA[", "]]>"),
            ("<?", "?>"),
            ("<!", ">"),
        ]
        .into_iter()
        .find(|(open, _)| rest.starts_with(open));
        if let Some((open, close)) = skip {
            let end = rest.find(close).map_or(rest.len(), |j| j + close.len());
            if open == "<!" && (rest[..end].contains('[') || !quotes_closed(&rest[..end])) {
                return Err(SvgError::Entity);
            }
            i = start + end;
            continue;
        }
        let (end, declared) = tag_end(b, start)?;
        i = end;
        xmlns += declared;
        if xmlns > MAX_XMLNS {
            return Err(SvgError::Namespaces);
        }
        if rest.starts_with("</") {
            depth = depth.saturating_sub(1);
        } else if !b[..end].ends_with(b"/>") {
            depth += 1;
            if depth > MAX_DEPTH {
                return Err(SvgError::TooDeep);
            }
        }
    }
    Ok(())
}

/// 따옴표가 모두 닫혔나(선언의 끝 `>` 가 따옴표 안에 있었는지 판정).
fn quotes_closed(s: &str) -> bool {
    let mut quote = None;
    for c in s.bytes() {
        match quote {
            Some(q) if c == q => quote = None,
            None if c == b'"' || c == b'\'' => quote = Some(c),
            _ => {}
        }
    }
    quote.is_none()
}

/// `start` 의 `<` 에서 (따옴표 밖 `>` 다음 위치, 네임스페이스 선언 수). 닫히지 않은 태그는 파서가 오류로 낸다.
fn tag_end(b: &[u8], start: usize) -> Result<(usize, usize), SvgError> {
    let (mut quote, mut attrs, mut xmlns, mut len) = (None, 0, 0, 0);
    for (n, &c) in b[start..].iter().enumerate() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => continue,
            (None, b'"' | b'\'') => quote = Some(c),
            (None, b'=') => {
                attrs += 1;
                // 기본 `xmlns="…"` 선언도 센다(형제마다 기본 네임스페이스를 바꾸는 증폭).
                if b[start..start + n].trim_ascii_end().ends_with(b"xmlns") {
                    xmlns += 1;
                }
            }
            (None, b':') if b[..start + n].ends_with(b"xmlns") => xmlns += 1,
            (None, b'>') => return Ok((start + n + 1, xmlns)),
            _ => {}
        }
        len += 1;
        if len > MAX_TAG_BYTES || attrs > MAX_TAG_ATTRS {
            return Err(SvgError::TagTooBig { at: start });
        }
    }
    Ok((b.len(), xmlns))
}

/// 중복 id 가 있거나, `<use>` 를 모두 펼친 인스턴스 수가 상한을 넘거나 참조 사슬이 너무 깊으면(순환 포함) Err.
/// Ok 는 use 를 펼쳤을 때 셰이핑될 글자 수(`check_text` 로 넘김).
pub(crate) fn check_use(doc: &Document) -> Result<u64, SvgError> {
    let mut ids = HashMap::new();
    for n in doc.descendants() {
        if let Some(id) = n.attribute("id") {
            if ids.insert(id, n).is_some() {
                return Err(SvgError::AmbiguousRef);
            }
        }
    }
    use_count(doc.root_element(), &ids, &mut HashMap::new(), 0).map(|(_, chars)| chars)
}

/// 출력 크기 검사(TooLarge) 뒤에 부른다 — 글자 수 상한 초과는 UseLimit.
pub(crate) fn check_text(chars: u64) -> Result<(), SvgError> {
    if chars > MAX_TEXT_CHARS {
        return Err(SvgError::UseLimit);
    }
    Ok(())
}

/// node 아래에서 펼쳐질 (use 수, 글자 수). 글자는 text·tspan·textPath 바로 아래 글만 세어 겹치지 않는다.
/// id 있는 노드(=use 대상)만 기억해 전체 O(노드 수).
fn use_count(
    node: Node,
    ids: &HashMap<&str, Node>,
    memo: &mut HashMap<NodeId, (u64, u64)>,
    depth: usize,
) -> Result<(u64, u64), SvgError> {
    // 트리 깊이 + use 사슬 깊이. 트리만으로 MAX_DEPTH 를 넘으면 어차피 TooDeep 이다.
    if depth > 2 * MAX_DEPTH {
        return Err(SvgError::TooDeep);
    }
    if let Some(&n) = memo.get(&node.id()) {
        return Ok(n);
    }
    let (mut total, mut chars) = (0u64, 0u64);
    if ["text", "tspan", "textPath"]
        .iter()
        .any(|&t| node.has_tag_name((SVG_NS, t)))
    {
        chars = node
            .children()
            .filter_map(|c| c.is_text().then(|| c.text()).flatten())
            .map(|s| s.chars().count() as u64)
            .sum();
    }
    if node.has_tag_name((SVG_NS, "use")) {
        let mut hrefs = node.attributes().filter(|a| a.name() == "href");
        let href = hrefs.next().map(|a| a.value());
        // href·xlink:href 둘 다, 또는 `%`(렌더러마다 퍼센트 디코딩이 다름) — 이 검사와 렌더러가
        // 서로 다른 대상을 따라갈 수 있다.
        if hrefs.next().is_some() || href.is_some_and(|v| v.contains('%')) {
            return Err(SvgError::AmbiguousRef);
        }
        let target = href.and_then(|v| v.trim().strip_prefix('#'));
        if let Some(&t) = target.and_then(|id| ids.get(id)) {
            let (uses, text) = use_count(t, ids, memo, depth + 1)?;
            (total, chars) = (1 + uses, text);
        }
    }
    for child in node.children().filter(Node::is_element) {
        let (uses, text) = use_count(child, ids, memo, depth + 1)?;
        total = total.saturating_add(uses);
        chars = chars.saturating_add(text);
        if total > MAX_USE_EXPANSION {
            return Err(SvgError::UseLimit);
        }
    }
    if node.attribute("id").is_some() {
        memo.insert(node.id(), (total, chars));
    }
    Ok((total, chars))
}

/// 모든 href 의 data: 이미지 개수·픽셀 합계가 문서 상한을 넘으면 Err(남기지 않을 요소의 것도 센다 — 거부 쪽).
pub(crate) fn check_images(doc: &Document) -> Result<(), SvgError> {
    let (mut count, mut pixels) = (0, 0);
    let hrefs = doc.descendants().flat_map(|n| n.attributes());
    for px in hrefs
        .filter(|a| a.name() == "href")
        .filter_map(|a| data_image_pixels(a.value()))
    {
        count += 1;
        pixels += px;
        if count > MAX_IMAGES || pixels > MAX_DOC_IMAGE_PIXELS {
            return Err(SvgError::ImageLimit);
        }
    }
    Ok(())
}

/// data: PNG/JPEG(base64) 이미지이고 헤더 크기가 상한 안이면 픽셀 수. 아니거나 크기를 못 읽으면 None(거부 쪽).
pub(crate) fn data_image_pixels(value: &str) -> Option<u64> {
    let (meta, payload) = strip_prefix_ci(value.trim(), "data:image/")?.split_once(',')?;
    let mut meta = meta.split(';');
    let kind = meta.next().unwrap_or_default();
    let raster = ["png", "jpeg", "jpg"]
        .iter()
        .any(|t| kind.eq_ignore_ascii_case(t));
    if !raster || !meta.any(|p| p.eq_ignore_ascii_case("base64")) {
        return None;
    }
    let (w, h) = image_size(&decode_base64(payload)?)?;
    let px = u64::from(w) * u64::from(h);
    (px <= MAX_IMAGE_PIXELS).then_some(px)
}

fn decode_base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// PNG IHDR 또는 JPEG SOF 의 (가로, 세로).
fn image_size(b: &[u8]) -> Option<(u32, u32)> {
    let be16 = |i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]));
    let be32 = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
    if b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16) == Some(b"IHDR") {
        return Some((be32(16)?, be32(20)?));
    }
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2;
    loop {
        if *b.get(i)? != 0xFF {
            return None;
        }
        let marker = *b.get(i + 1)?;
        match marker {
            0xFF => i += 1,
            0x01 | 0xD0..=0xD7 => i += 2,
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                return Some((u32::from(be16(i + 7)?), u32::from(be16(i + 5)?)));
            }
            _ => i += 2 + usize::from(be16(i + 2)?),
        }
    }
}

#[cfg(test)]
mod tests {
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
        let body = format!(
            r#"<!-- it's > --><path d="{d}" fill="{fill}" data-x="a>b"/><text>it's</text>"#
        );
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

    #[test]
    fn long_attribute_is_dropped_but_long_image_href_is_kept() {
        let mut raw = png_bytes(1, 1);
        raw.resize(60_000, 0);
        let href = format!("data:image/png;base64,{}", encode(&raw));
        let fill = "#".repeat(72_000);
        let body =
            format!(r#"<path fill="{fill}"/><path d="M0 1"/><image href="{href}" width="1"/>"#);
        let out = timed("long_attrs", &svg("", &body)).unwrap();
        assert!(!out.contains(&fill) && out.contains(r#"d="M0 1""#) && out.contains(&href));
    }
}
