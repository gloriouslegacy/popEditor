//! 업로드 SVG 정리(명세 공통 Q4, render.md R3): 허용 목록에 있는 SVG 요소·속성·CSS 선언만 다시 써서
//! 스크립트·이벤트 속성·링크·외부 참조(외부 이미지·외부 폰트·외부 스타일)를 없앤다.
//! 남기는 참조는 문서 안 `#id` 와 크기 상한 안의 data: PNG/JPEG(base64) 이미지뿐이다.
//! usvg 로 풀어 다시 쓰지 않는 이유: 폰트 없이 파싱하면 `<text>` 가 사라진다.

use crate::svg_css::{clean_decls, css_safe, strip_comments, style_css};
use crate::svg_limits;
use roxmltree::{Attribute, Document, Node, ParsingOptions};
use std::fmt;

/// 입력·출력 상한 — 명세에서 가장 큰 SVG 업로드 상한(F5 첨부 20MB)과 같다.
pub const MAX_SVG_BYTES: usize = 20 * 1024 * 1024;
const MAX_NODES: u32 = 1_000_000;
pub(crate) const MAX_DEPTH: usize = 256;

pub(crate) const SVG_NS: &str = "http://www.w3.org/2000/svg";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// 그림에 필요한 정적 SVG 요소. 목록 밖(script·foreignObject·animate·set·font·iframe 등)은 하위째 버린다.
/// `<a>` 는 링크만 버리고 내용은 남긴다(write_children).
const ELEMENTS: &str = "svg g defs symbol use switch title desc style \
    path rect circle ellipse line polyline polygon text tspan textPath image \
    linearGradient radialGradient stop pattern clipPath mask marker \
    filter feBlend feColorMatrix feComponentTransfer feComposite feConvolveMatrix \
    feDiffuseLighting feDisplacementMap feDistantLight feDropShadow feFlood \
    feFuncA feFuncB feFuncG feFuncR feGaussianBlur feImage feMerge feMergeNode \
    feMorphology feOffset fePointLight feSpecularLighting feSpotLight feTile feTurbulence";

/// 앱 크레이트가 E_FILE_SIZE(TooLarge)·E_FILE_BROKEN(그 밖)으로 매핑한다.
#[derive(Debug)]
pub enum SvgError {
    TooLarge {
        len: usize,
    },
    NotUtf8,
    /// `<!ENTITY` 선언 또는 DOCTYPE 내부 서브셋(`[`) — 엔티티 확장 공격(billion laughs·이차 증폭)을 막으려 거부한다.
    Entity,
    Parse(roxmltree::Error),
    /// 루트가 SVG 네임스페이스의 `<svg>` 가 아니다.
    NotSvg,
    TooDeep,
    /// 태그 하나가 길이·속성 수 상한을 넘었다(속성 폭탄, svg_limits).
    TagTooBig {
        at: usize,
    },
    /// `<use>` 를 펼친 인스턴스 수·글자 수, 또는 필터 원소 수·비용 값이 상한을 넘었다.
    UseLimit,
    /// `xmlns:` 선언 총수가 상한을 넘었다(네임스페이스 증폭, svg_limits).
    Namespaces,
    /// 중복 `id`, href·xlink:href 가 둘 다 있거나 href 에 `%` 가 든 `<use>` — 렌더러마다 참조 대상이 달라질 수 있다.
    AmbiguousRef,
    /// data: 이미지의 개수·픽셀 합계가 문서 상한을 넘었다.
    ImageLimit,
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len } => write!(f, "svg too large len={len} max={MAX_SVG_BYTES}"),
            Self::NotUtf8 => f.write_str("svg is not utf-8"),
            Self::Entity => f.write_str("svg declares entities"),
            Self::Parse(e) => write!(f, "svg parse failed: {e}"),
            Self::NotSvg => f.write_str("root element is not svg"),
            Self::TooDeep => write!(f, "svg nesting deeper than {MAX_DEPTH}"),
            Self::TagTooBig { at } => write!(f, "svg tag too big at={at}"),
            Self::UseLimit => f.write_str("svg use expansion, text or filter cost too large"),
            Self::Namespaces => f.write_str("svg declares too many namespaces"),
            Self::AmbiguousRef => f.write_str("svg has duplicate id or use with two hrefs"),
            Self::ImageLimit => f.write_str("svg data images exceed count or pixel limit"),
        }
    }
}

impl std::error::Error for SvgError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(e) => Some(e),
            _ => None,
        }
    }
}

/// 정리본(UTF-8 SVG, XML 선언·DOCTYPE·주석 없음)을 돌려준다.
pub fn svg_clean(bytes: &[u8]) -> Result<Vec<u8>, SvgError> {
    if bytes.len() > MAX_SVG_BYTES {
        return Err(SvgError::TooLarge { len: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| SvgError::NotUtf8)?;
    // 엔티티가 없으면 DTD 가 있어도 확장할 것이 없다(외부 DTD 는 읽지 않음).
    if text.contains("<!ENTITY") {
        return Err(SvgError::Entity);
    }
    svg_limits::prescan(text)?;
    let opt = ParsingOptions {
        allow_dtd: true,
        nodes_limit: MAX_NODES,
        ..ParsingOptions::default()
    };
    let doc = Document::parse_with_options(text, opt).map_err(SvgError::Parse)?;
    let root = doc.root_element();
    if !root.has_tag_name((SVG_NS, "svg")) {
        return Err(SvgError::NotSvg);
    }
    let text_chars = svg_limits::check_use(&doc)?;
    svg_limits::check_images(&doc)?;
    svg_limits::check_filters(&doc)?;
    let mut out = String::with_capacity(text.len());
    write_element(root, 0, &mut out)?;
    // 이스케이프로 입력보다 커질 수 있다.
    if out.len() > MAX_SVG_BYTES {
        return Err(SvgError::TooLarge { len: out.len() });
    }
    svg_limits::check_text(text_chars)?;
    Ok(out.into_bytes())
}

fn write_element(node: Node, depth: usize, out: &mut String) -> Result<(), SvgError> {
    let name = node.tag_name().name();
    // `<style>` 은 정리 결과를 한 번만 만들고, 남는 선언이 없으면 요소째 버린다.
    let css = (name == "style").then(|| style_css(node));
    if css.as_ref().is_some_and(String::is_empty) {
        return Ok(());
    }
    out.push('<');
    out.push_str(name);
    if depth == 0 {
        out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
        out.push_str(" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
    }
    write_attrs(node, name, out);
    out.push('>');
    match css {
        Some(css) => escape(&css, false, out),
        None => write_children(node, depth, out)?,
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
    Ok(())
}

fn write_attrs(node: Node, name: &str, out: &mut String) {
    for attr in node.attributes() {
        // CSS 값 하나가 상한을 넘으면 그 속성만 버린다(문서는 거부하지 않음). 기하(`d`·`points`)와
        // `<image>` href 는 제외 — 입력·태그·이미지 상한이 따로 막는다.
        let exempt =
            matches!(attr.name(), "d" | "points") || (name == "image" && attr.name() == "href");
        if attr.value().len() > svg_limits::MAX_ATTR_BYTES && !exempt {
            continue;
        }
        let Some(prefix) = kept_prefix(&attr) else {
            continue;
        };
        let style;
        let value = if prefix.is_empty() && attr.name() == "style" {
            style = clean_decls(&strip_comments(attr.value()));
            if style.is_empty() {
                continue;
            }
            &style
        } else {
            attr.value()
        };
        out.push(' ');
        out.push_str(prefix);
        out.push_str(attr.name());
        out.push_str("=\"");
        escape(value, true, out);
        out.push('"');
    }
}

fn write_children(node: Node, depth: usize, out: &mut String) -> Result<(), SvgError> {
    if depth >= MAX_DEPTH {
        return Err(SvgError::TooDeep);
    }
    for child in node.children() {
        if child.is_text() {
            escape(child.text().unwrap_or_default(), false, out);
        } else if child.has_tag_name((SVG_NS, "a")) {
            write_children(child, depth + 1, out)?;
        } else if child.is_element() && keep_element(child) {
            write_element(child, depth + 1, out)?;
        }
    }
    Ok(())
}

fn keep_element(node: Node) -> bool {
    let tag = node.tag_name();
    let listed = ELEMENTS.split_ascii_whitespace().any(|e| e == tag.name());
    if tag.namespace() != Some(SVG_NS) || !listed {
        return false;
    }
    // href 가 외부·크기 초과 이미지면 그림째 버린다(빈 `<style>` 은 write_element 가 버림).
    tag.name() != "image"
        || node
            .attributes()
            .any(|a| a.name() == "href" && safe_ref(a.value()))
}

/// 남길 속성이면 붙일 접두어. 이벤트(on*)·외부 href·위험 값·모르는 네임스페이스는 None.
fn kept_prefix(attr: &Attribute) -> Option<&'static str> {
    let prefix = match attr.namespace() {
        None => "",
        Some(XLINK_NS) => "xlink:",
        Some(XML_NS) if matches!(attr.name(), "space" | "lang") => "xml:",
        Some(_) => return None,
    };
    let name = attr.name();
    if prefix.is_empty() && strip_prefix_ci(name, "on").is_some() {
        return None;
    }
    if name == "href" && !safe_ref(attr.value()) {
        return None;
    }
    css_safe(attr.value()).then_some(prefix)
}

/// 문서 안 참조(`#id`) 또는 크기 상한 안의 data: PNG/JPEG(base64) 이미지.
fn safe_ref(value: &str) -> bool {
    value.trim().starts_with('#') || svg_limits::data_image_pixels(value).is_some()
}

pub(crate) fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
}

fn escape(text: &str, in_attr: bool, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if in_attr => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(svg: &str) -> String {
        let out = String::from_utf8(svg_clean(svg.as_bytes()).unwrap()).unwrap();
        // 정리본은 다시 읽히고 렌더 가능한 SVG 여야 한다.
        usvg::Tree::from_data(out.as_bytes(), &usvg::Options::default()).unwrap();
        out
    }

    fn svg(body: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10">{body}</svg>"#
        )
    }

    #[test]
    fn removes_script_events_and_foreign_object() {
        let out = clean(&svg(concat!(
            r#"<script>alert(1)</script><g onclick="alert(2)" ONLOAD="x()">"#,
            r#"<rect width="5" height="5" onmouseover="y()"/></g>"#,
            r#"<foreignObject><div xmlns="http://www.w3.org/1999/xhtml">hi</div></foreignObject>"#,
            r#"<set attributeName="href" to="javascript:alert(3)"/>"#,
        )));
        for bad in [
            "script",
            "alert",
            "onclick",
            "ONLOAD",
            "onmouseover",
            "foreignObject",
            "<set",
        ] {
            assert!(!out.contains(bad), "{bad} left in {out}");
        }
        assert!(out.contains(r#"<rect width="5" height="5">"#), "{out}");
    }

    #[test]
    fn removes_external_references() {
        let out = clean(&svg(concat!(
            r#"<image href="https://evil.example/a.png" width="1" height="1"/>"#,
            r#"<image xlink:href="file:///etc/passwd" width="1" height="1"/>"#,
            r#"<use href="other.svg#x"/><a href="javascript:alert(1)"><rect width="1" height="1"/></a>"#,
            r#"<rect width="1" height="1" fill="url(http://evil.example/p#g)"/>"#,
            r#"<rect width="1" height="1" style="fill:URL( 'https://evil.example/x' )"/>"#,
            r#"<rect width="1" height="1" style="fill:\75 rl(http://evil.example)"/>"#,
            r#"<image href="data:image/svg+xml;base64,PHN2Zz4=" width="1" height="1"/>"#,
            r#"<style>@import url(https://evil.example/f.css);</style>"#,
            r#"<style>@font-face{font-family:x;src:url(https://evil.example/f.woff)}</style>"#,
        )));
        for bad in [
            "evil",
            "file:",
            "other.svg",
            "javascript",
            "svg+xml",
            "<style",
            "style=",
        ] {
            assert!(!out.contains(bad), "{bad} left in {out}");
        }
    }

    #[test]
    fn keeps_internal_refs_data_images_and_text() {
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        let out = clean(&svg(&format!(
            r##"<defs><linearGradient id="g"><stop offset="0" stop-color="red"/></linearGradient></defs><rect id="r" width="5" height="5" fill="url(#g)" style="fill: url('#g')"/><use xlink:href="#r"/><image href="{png}" width="1" height="1"/><style>rect{{fill:url(#g)}}</style><text x="1" y="5" xml:space="preserve">A &amp; B &lt;C&gt;</text>"##
        )));
        for good in [
            r##"fill="url(#g)""##,
            r##"xlink:href="#r""##,
            png,
            "<style>",
            "A &amp; B &lt;C&gt;",
            "xml:space",
        ] {
            assert!(out.contains(good), "{good} missing in {out}");
        }
    }

    #[test]
    fn doctype_without_entities_is_ok_but_entities_are_rejected() {
        let doctype = r#"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">"#;
        clean(&format!(
            "{doctype}{}",
            svg("<rect width=\"1\" height=\"1\"/>")
        ));
        let laughs = r#"<!DOCTYPE svg [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">]><svg xmlns="http://www.w3.org/2000/svg"><text>&b;&b;&b;</text></svg>"#;
        assert!(matches!(
            svg_clean(laughs.as_bytes()),
            Err(SvgError::Entity)
        ));
    }

    #[test]
    fn limits_and_broken_input_are_err() {
        let big = vec![b' '; MAX_SVG_BYTES + 1];
        assert!(matches!(svg_clean(&big), Err(SvgError::TooLarge { .. })));
        assert!(matches!(
            svg_clean(&[0xff, 0xfe, 0x00]),
            Err(SvgError::NotUtf8)
        ));
        assert!(matches!(svg_clean(b"<svg"), Err(SvgError::Parse(_))));
        assert!(matches!(svg_clean(b"<html/>"), Err(SvgError::NotSvg)));
        assert!(matches!(svg_clean(b"<svg/>"), Err(SvgError::NotSvg)));
        let deep = svg(&format!(
            "{}{}",
            "<g>".repeat(100_000),
            "</g>".repeat(100_000)
        ));
        assert!(matches!(svg_clean(deep.as_bytes()), Err(SvgError::TooDeep)));
        // 입력은 상한 안이어도 이스케이프(> → &gt;)로 출력이 상한을 넘으면 Err.
        let grows = svg(&format!("<text>{}</text>", ">".repeat(6 * 1024 * 1024)));
        assert!(matches!(
            svg_clean(grows.as_bytes()),
            Err(SvgError::TooLarge { .. })
        ));
    }

    #[test]
    fn style_keeps_only_allowed_declarations() {
        let out = clean(&svg(concat!(
            r#"<rect width="1" height="1" style="fill:red;background:image-set('x.png' 1x);"#,
            r#"stroke:src(x);position:fixed;opacity:/*;z-index:9*/.5"/>"#,
            r#"<style>*{position:fixed;inset:0}rect{fill:image-set(url(#a) 1x)}"#,
            r#".c{stroke:rgb(1,2,3);z-index:9}@media print{rect{fill:red}}</style>"#,
        )));
        for bad in [
            "image-set",
            "src(",
            "position",
            "inset",
            "z-index",
            "@media",
            "*{",
        ] {
            assert!(!out.contains(bad), "{bad} left in {out}");
        }
        for good in [
            r#"style="fill:red;opacity:.5""#,
            "<style>.c{stroke:rgb(1,2,3)}</style>",
        ] {
            assert!(out.contains(good), "{good} missing in {out}");
        }
        let fixed = clean(&svg("<style>*{position:fixed}</style>"));
        assert!(
            !fixed.contains("<style") && !fixed.contains("position"),
            "{fixed}"
        );
    }

    #[test]
    fn oversized_style_is_dropped_fast() {
        let body = format!("<style>rect{{{}}}</style>", "a:b;".repeat(512 * 1024));
        let start = std::time::Instant::now();
        let out = clean(&svg(&body));
        let ms = start.elapsed().as_millis();
        println!("style_2mb_ms={ms}");
        assert!(ms < 1000, "{ms}ms");
        assert!(!out.contains("<style") && !out.contains("a:b"), "{out}");
    }

    fn node_count(g: &usvg::Group) -> usize {
        g.children()
            .iter()
            .map(|n| match n {
                usvg::Node::Group(g) => 1 + node_count(g),
                _ => 1,
            })
            .sum()
    }

    /// Illustrator 식 정상 로고(CDATA `<style>`·class·text·linearGradient)는 모양이 그대로 남는다.
    #[test]
    fn illustrator_logo_keeps_classes_text_and_gradient() {
        let logo = concat!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
            "<!-- Generator: Adobe Illustrator 27.0.0, SVG Export Plug-In . SVG Version: 6.00 Build 0)  -->\n",
            r#"<svg version="1.1" id="Layer_1" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" x="0px" y="0px" viewBox="0 0 200 100" style="enable-background:new 0 0 200 100;" xml:space="preserve">"#,
            "\n<style type=\"text/css\">\n\t",
            "<![CDATA[.st0{fill:#E60012;}.st1{stroke:#000;stroke-miterlimit:10;}.st2{fill:url(#SVGID_1_);}]]>\n</style>\n",
            r#"<linearGradient id="SVGID_1_" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="100" y2="0"><stop offset="0" style="stop-color:#FFFFFF"/><stop offset="1" style="stop-color:#000000"/></linearGradient>"#,
            r#"<rect class="st0" width="100" height="50"/><rect class="st2" x="100" width="100" height="50"/><path class="st1" d="M0 60H200"/>"#,
            r#"<text transform="matrix(1 0 0 1 10 90)" class="st0" style="font-family:'Pretendard'; font-size:24px;">LOGO</text></svg>"#,
        );
        let out = clean(logo);
        let flat: String = out.split_whitespace().collect();
        for good in [
            ".st0{fill:#E60012}",
            ".st1{stroke:#000;stroke-miterlimit:10}",
            ".st2{fill:url(#SVGID_1_)}",
            "class=\"st0\"",
            "<text",
            "<linearGradient",
            "LOGO</text>",
        ] {
            assert!(flat.contains(good), "{good} missing in {out}");
        }
        let tree =
            |s: &str| usvg::Tree::from_data(s.as_bytes(), &usvg::Options::default()).unwrap();
        let (before, after) = (tree(logo), tree(&out));
        let nodes = node_count(before.root());
        assert!(nodes >= 3, "usvg kept {nodes} nodes");
        assert_eq!(nodes, node_count(after.root()));
        assert_eq!(
            before.root().abs_bounding_box(),
            after.root().abs_bounding_box()
        );
    }

    #[test]
    fn link_is_removed_but_children_are_kept() {
        let out = clean(&svg(concat!(
            r#"<a href="https://evil.example"><rect width="1" height="1"/></a>"#,
            r##"<text x="1" y="5"><a href="#x">hi</a></text>"##,
        )));
        assert!(!out.contains("<a") && !out.contains("evil"), "{out}");
        assert!(out.contains(r#"<rect width="1" height="1">"#), "{out}");
        assert!(out.contains(r#"<text x="1" y="5">hi</text>"#), "{out}");
    }
}
