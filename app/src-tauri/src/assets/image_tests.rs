// assets::image 테스트 — T5.10 SVG 정리본(엔티티 거부)·루트 크기, JPG 헤더.
use super::*;
use crate::assets::tests::code;

const NS: &str = r#"xmlns="http://www.w3.org/2000/svg""#;

fn svg_code(doc: &str) -> String {
    code(svg("n.svg", doc.as_bytes()).map(|_| ()))
}

#[test]
fn t5_10_svg_entity_is_e_file_broken_with_resave_hint() {
    let doc = format!(r#"<!DOCTYPE svg [<!ENTITY a "x">]><svg {NS} width="1">&a;</svg>"#);
    let err = svg("e.svg", doc.as_bytes()).err().expect("entity");
    let params = [("file", "e.svg"), ("hint", SVG_RESAVE_HINT)];
    assert_eq!(err, AppError::new(ErrorCode::FileBroken, &params));
}

#[test]
fn t5_10_svg_script_and_external_refs_are_removed() {
    let image = r#"<image href="https://x.test/a.png" width="1" height="1"/>"#;
    let doc = format!(
        r#"<svg {NS} width="10" height="10"><script>a()</script>{image}<circle r="2"/></svg>"#
    );
    let a = svg("s.svg", doc.as_bytes()).expect("clean ok");
    let text = String::from_utf8(a.bytes.into_owned()).unwrap();
    for bad in ["script", "x.test"] {
        assert!(!text.contains(bad), "{bad}: {text}");
    }
    assert!(text.contains("<circle"));
}

#[test]
fn svg_size_reads_width_height_then_viewbox() {
    let size = |attrs: &str| svg_size(format!("<svg {NS} {attrs}></svg>").as_bytes());
    assert_eq!(size(r#"width="120px" height="80.2""#), Some((120, 81)));
    let percent = r#"width="100%" height="100%" viewBox="0 0 300,150""#;
    assert_eq!(size(percent), Some((300, 150)));
    let stroke = r#"stroke-width="3" viewBox="0 0 40 20""#;
    assert_eq!(size(stroke), Some((40, 20)));
    assert_eq!(size(r#"width="10mm" height="10mm""#), None);
    assert_eq!(size(r#"viewBox="0 0 0 10""#), None);
    // 0·해석 불가·mm 단위는 viewBox 로 넘어간다.
    let view = r#"viewBox="0 0 64 32""#;
    for wh in [
        r#"width="0" height="0""#,
        r#"width="abc" height="20""#,
        r#"width="10mm" height="10mm""#,
        r#"width="100" height="0""#,
    ] {
        assert_eq!(size(&format!("{wh} {view}")), Some((64, 32)), "{wh}");
    }
    let zero = format!(r#"<svg {NS} width="0" height="0"/>"#);
    assert_eq!(svg_code(&zero), "E_FILE_BROKEN", "no viewBox");
    assert_eq!(size(""), None);
    assert_eq!(svg_code(&format!("<svg {NS}/>")), "E_FILE_BROKEN");
}

#[test]
fn jpg_header_size_is_read() {
    // SOI + SOF0(높이 30·폭 40) — 크기 판별에 필요한 헤더만.
    let jpg = [
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 30, 0x00, 40, 0x03, 1, 0x22, 0, 2, 0x11, 1,
        3, 0x11, 1,
    ];
    let a = Images.convert("p.jpeg", "jpeg", &jpg).unwrap();
    let a = a.expect("asset");
    assert_eq!((a.ext, a.mime, a.w, a.h), ("jpg", "image/jpeg", 40, 30));
}
