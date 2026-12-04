//! svg_clean 의 CSS 부분: style 속성·`<style>` 에서 허용 선언만 남기고, 속성 값의 위험한 CSS 를 거른다.
//! 모든 검사는 값 길이에 선형이다(한 번 훑기 — 반복 `url(` 같은 이차 시간 입력 방어).

use roxmltree::Node;

/// `<style>` 본문 길이 상한 — 넘으면 그 `<style>` 을 버린다.
const MAX_STYLE_BYTES: usize = 1024 * 1024;

/// style 속성·`<style>` 에 남길 CSS 속성(정렬 — 이진 탐색) — 그림 속성만(position·z-index·inset 같은 레이아웃 속성 없음).
const STYLE_PROPS: &[&str] = &[
    "alignment-baseline",
    "baseline-shift",
    "clip-path",
    "clip-rule",
    "color",
    "display",
    "dominant-baseline",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "flood-color",
    "flood-opacity",
    "font-family",
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "image-rendering",
    "isolation",
    "letter-spacing",
    "lighting-color",
    "marker-end",
    "marker-mid",
    "marker-start",
    "mask",
    "mix-blend-mode",
    "opacity",
    "overflow",
    "paint-order",
    "shape-rendering",
    "stop-color",
    "stop-opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "text-decoration",
    "text-rendering",
    "transform",
    "transform-origin",
    "visibility",
    "word-spacing",
];

fn style_prop(name: &str) -> bool {
    STYLE_PROPS
        .binary_search(&name.to_ascii_lowercase().as_str())
        .is_ok()
}

/// CSS 값 안 `(` 앞에 올 수 있는 함수. 그 밖(image-set·src·var·attr·calc 등)이 든 선언은 버린다.
const STYLE_FUNCS: &str = "url rgb rgba hsl hsla matrix translate scale rotate skewX skewY";

/// `<style>` 본문에서 허용 선언만 남긴 규칙들. @규칙(@import·@font-face·@media 등)·특수 선택자는 버린다.
/// 본문이 MAX_STYLE_BYTES 를 넘으면 빈 문자열(그 `<style>` 을 버림).
pub(crate) fn style_css(node: Node) -> String {
    let texts = || node.children().filter_map(|c| c.text());
    if texts().map(str::len).sum::<usize>() > MAX_STYLE_BYTES {
        return String::new();
    }
    let css = strip_comments(&texts().collect::<String>());
    let mut out = String::new();
    for rule in css.split('}') {
        let Some((selector, decls)) = rule.split_once('{') else {
            continue;
        };
        let (selector, decls) = (selector.trim(), clean_decls(decls));
        let odd = selector.contains(['@', '<', '"', '\'', '\\', '(', ';']);
        if !selector.is_empty() && !odd && !decls.is_empty() {
            out.push_str(&format!("{selector}{{{decls}}}"));
        }
    }
    out
}

/// 선언 목록(`a:b;c:d`)에서 허용 속성·안전한 값만 남긴다.
pub(crate) fn clean_decls(decls: &str) -> String {
    let kept: Vec<String> = decls
        .split(';')
        .filter_map(|d| {
            let (name, value) = d.split_once(':')?;
            let (name, value) = (name.trim(), value.trim());
            (style_prop(name) && style_value_safe(value)).then(|| format!("{name}:{value}"))
        })
        .collect();
    kept.join(";")
}

/// 함수는 STYLE_FUNCS 만, url() 은 `#id` 만, 따옴표 짝이 맞고 괄호·이스케이프 장난이 없어야 한다.
fn style_value_safe(value: &str) -> bool {
    let balanced = ['"', '\'']
        .iter()
        .all(|&q| value.matches(q).count().is_multiple_of(2));
    if !balanced || value.contains(['{', '}', '<', '>', '@']) || !css_safe(value) {
        return false;
    }
    value.match_indices('(').all(|(i, _)| {
        let head = &value[..i];
        let start = head
            .bytes()
            .rposition(|b| !(b.is_ascii_alphanumeric() || b == b'-'))
            .map_or(0, |s| s + 1);
        STYLE_FUNCS
            .split_ascii_whitespace()
            .any(|f| f.eq_ignore_ascii_case(&head[start..]))
    })
}

/// CSS 주석을 없앤다(주석으로 선언 경계를 숨기는 우회 방지). 닫히지 않은 주석은 끝까지.
pub(crate) fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = rest[i + 2..].find("*/").map_or("", |j| &rest[i + 4 + j..]);
    }
    out.push_str(rest);
    out
}

/// CSS·속성 값 검사: @import·스크립트 URL·CSS 이스케이프(검사 우회 방지)가 있거나
/// `url(` 이 `#id` 가 아닌 것을 가리키거나 `)` 로 닫히지 않으면 false.
/// data: 이미지는 href 로만 남긴다 — 문서 전체 이미지 상한(svg_limits::check_images)이 href 만 센다.
pub(crate) fn css_safe(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if ["@import", "javascript:", "expression(", "\\"]
        .iter()
        .any(|bad| lower.contains(bad))
    {
        return false;
    }
    // 한 번 훑기: url( 다음 첫 `)` 까지 판정하고 그 뒤부터 이어서 찾는다.
    let mut rest = lower.as_str();
    while let Some(i) = rest.find("url(") {
        let after = &rest[i + 4..];
        let Some(j) = after.find(')') else {
            return false;
        };
        if !after[..j].trim().trim_matches(['"', '\'']).starts_with('#') {
            return false;
        }
        rest = &after[j + 1..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn url_scan_is_linear_and_unclosed_url_is_rejected() {
        let start = Instant::now();
        let value = "url(#a ".repeat(2 * 1024 * 1024 / 7);
        assert!(!css_safe(&value));
        assert!(!style_value_safe(&value));
        let ms = start.elapsed().as_millis();
        println!("url_scan_ms={ms}");
        assert!(start.elapsed() < Duration::from_secs(1), "{ms}ms");
        assert!(css_safe("url(#a) url( '#b' )"));
        assert!(!css_safe("url(#a) url(data:image/png;base64,AAAA)"));
    }

    #[test]
    fn style_props_are_sorted_for_binary_search() {
        assert!(STYLE_PROPS.is_sorted());
        assert!(style_prop("Stroke-Width") && !style_prop("position"));
    }
}
