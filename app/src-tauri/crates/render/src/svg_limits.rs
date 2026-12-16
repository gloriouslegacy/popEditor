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
/// 필터 원소(`fe*`) 수 상한 — 원소마다 영역 크기 레이어를 새로 그린다(출력 CPU 방어).
const MAX_FILTER_PRIMITIVES: usize = 32;
/// 비용이 값에 비례해 커지는 필터 속성의 상한: (원소, 속성, 최댓값). 값마다 숫자 1~2개.
const FILTER_COST_CAPS: [(&str, &str, f64); 3] = [
    ("feMorphology", "radius", 32.0),
    ("feTurbulence", "numOctaves", 8.0),
    ("feConvolveMatrix", "order", 5.0),
];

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

/// 필터 원소 수, 또는 `FILTER_COST_CAPS` 값이 상한을 넘거나 숫자가 아니면 UseLimit(펼침 비용 상한과 같은 종류).
/// 정리에서 버려질 원소·속성도 센다(거부 쪽).
pub(crate) fn check_filters(doc: &Document) -> Result<(), SvgError> {
    let mut count = 0;
    for n in doc.descendants() {
        let name = n.tag_name().name();
        if !name.starts_with("fe") {
            continue;
        }
        count += 1;
        let over = FILTER_COST_CAPS
            .iter()
            .filter(|(el, _, _)| *el == name)
            .filter_map(|(_, attr, max)| Some((n.attribute(*attr)?, *max)))
            .any(|(v, max)| {
                v.split(|c: char| c == ',' || c.is_ascii_whitespace())
                    .filter(|t| !t.is_empty())
                    .any(|t| !t.parse::<f64>().is_ok_and(|x| x <= max))
            });
        if count > MAX_FILTER_PRIMITIVES || over {
            return Err(SvgError::UseLimit);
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
#[path = "svg_limits_tests.rs"]
mod tests;
