// from_ai 테스트(from_ai.rs 의 `mod tests`): 정책 표(design-format F5)대로 고치거나 버린 시안이 validate_design 을 통과한다.
use super::*;
use crate::ai_wire::{extract_json, parse_wire};
use crate::validate_design;
use serde_json::json;

const FENCED: &str = include_str!("../../../../shared/fixtures/ai-wire/fenced.txt");

fn key(c: &str) -> String {
    format!("{}.png", c.repeat(64))
}

fn preset() -> Preset {
    serde_json::from_value(json!({
        "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
        "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
        "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
        "brand": { "logos": [key("b")], "colors": [],
            "titleFont": { "family": "Pretendard", "weight": 700 },
            "bodyFont": { "family": "Pretendard", "weight": 400 },
            "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
        "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 },
        "logoAnchor": "none"
    }))
    .unwrap()
}

/// 첨부 1개·로고 1개로 정규화한다. 성공한 시안은 항상 `validate_design` 을 통과해야 한다.
fn run(elements: Value) -> Result<(Value, AiFixes), WireError> {
    let draft = serde_json::from_value(json!({ "background": "#FFFFFF", "elements": elements }));
    let (design, fixes) = from_ai(&draft.unwrap(), &preset(), &[key("a")], u32::MAX)?;
    assert_eq!(validate_design(&design, &preset()), vec![]);
    Ok((serde_json::to_value(design).unwrap(), fixes))
}

/// 기본 요소에 `props` 를 덮어쓴다.
fn el(kind: &str, props: Value) -> Value {
    let mut e = json!({ "kind": kind, "x": 1, "y": 2, "w": 3, "h": 4,
        "text": "봄", "size": 10, "color": "#111111", "geom": "rect", "attachment": 1 });
    let map = e.as_object_mut().unwrap();
    map.extend(props.as_object().unwrap().clone());
    e
}

fn fixes(dropped: usize, clamped: usize, recolored: usize, truncated: usize) -> AiFixes {
    AiFixes {
        dropped,
        clamped,
        recolored,
        truncated,
    }
}

#[test]
fn fenced_fixture_becomes_valid_design_without_fixes() {
    let wire = extract_json(FENCED).and_then(parse_wire).unwrap();
    let (design, got) = from_ai(&wire.designs[0], &preset(), &[key("a")], 0xa1b2c3d4).unwrap();
    assert_eq!(validate_design(&design, &preset()), vec![]);
    assert_eq!(got, AiFixes::default());
    let d = serde_json::to_value(design).unwrap();
    assert_eq!(
        d["canvas"],
        json!({ "w": 1080, "h": 1920, "background": "#FFF4E6" })
    );
    assert_eq!(d["elements"][0]["src"], json!(key("a")));
    assert_eq!(
        d["elements"][1]["stroke"],
        json!({ "color": "#111111", "width": 4 })
    );
    assert_eq!(
        d["elements"][2],
        json!({ "id": "a1b2c3d6", "kind": "text", "role": "title", "x": 90, "y": 1200, "w": 900,
            "h": 120, "rotation": 0.0, "text": "봄 시즌 {세일} 30%",
            "font": { "family": "Pretendard", "weight": 400 }, "size": 96, "color": "#111111",
            "align": "center", "lineHeight": 1.25 })
    );
    assert_eq!(d["elements"][3]["src"], json!(key("b")));
}

#[test]
fn values_are_fixed_by_policy() {
    let long = "가".repeat(501);
    for (kind, field, given, want, fix) in [
        ("text", "x", json!(-1e300), json!(-16384), fixes(0, 1, 0, 0)),
        ("text", "y", json!(32769), json!(32768), fixes(0, 1, 0, 0)),
        ("text", "x", json!(89.5), json!(90), fixes(0, 0, 0, 0)),
        ("text", "w", json!(0), json!(1), fixes(0, 1, 0, 0)),
        ("text", "h", json!(1e300), json!(32768), fixes(0, 1, 0, 0)),
        ("text", "size", json!(2001), json!(2000), fixes(0, 1, 0, 0)),
        ("text", "size", json!(0), json!(1), fixes(0, 1, 0, 0)),
        ("shape", "radius", json!(-5), json!(0), fixes(0, 1, 0, 0)),
        (
            "text",
            "lineHeight",
            json!(0.79),
            json!(0.8),
            fixes(0, 1, 0, 0),
        ),
        (
            "text",
            "lineHeight",
            json!(3.01),
            json!(3.0),
            fixes(0, 1, 0, 0),
        ),
        (
            "text",
            "lineHeight",
            json!(1.55),
            json!(1.55),
            fixes(0, 0, 0, 0),
        ),
        (
            "text",
            "lineHeight",
            json!("1.5"),
            json!(1.25),
            fixes(0, 0, 0, 0),
        ),
        (
            "text",
            "rotation",
            json!(-15),
            json!(345.0),
            fixes(0, 0, 0, 0),
        ),
        (
            "text",
            "rotation",
            json!(359.999),
            json!(0.0),
            fixes(0, 0, 0, 0),
        ),
        (
            "text",
            "color",
            json!("#abcdef"),
            json!("#ABCDEF"),
            fixes(0, 0, 0, 0),
        ),
        (
            "text",
            "color",
            json!("red"),
            json!("#000000"),
            fixes(0, 0, 1, 0),
        ),
        (
            "text",
            "color",
            json!(null),
            json!("#000000"),
            fixes(0, 0, 1, 0),
        ),
        (
            "shape",
            "fill",
            json!("#abc"),
            json!("#CCCCCC"),
            fixes(0, 0, 1, 0),
        ),
        ("shape", "fill", json!(null), json!(null), fixes(0, 0, 0, 0)),
        (
            "shape",
            "stroke",
            json!(7),
            json!({ "color": "#CCCCCC", "width": 1 }),
            fixes(0, 0, 1, 0),
        ),
        (
            "text",
            "text",
            json!(long),
            json!("가".repeat(500)),
            fixes(0, 0, 0, 1),
        ),
        (
            "text",
            "align",
            json!("justify"),
            json!("left"),
            fixes(0, 0, 0, 0),
        ),
        (
            "text",
            "role",
            json!("hero"),
            json!(null),
            fixes(0, 0, 0, 0),
        ),
        (
            "image",
            "fit",
            json!("zoom"),
            json!("cover"),
            fixes(0, 0, 0, 0),
        ),
    ] {
        let (d, got) = run(json!([el(kind, json!({ field: given }))])).unwrap();
        assert_eq!(d["elements"][0][field], want, "{field} {given}");
        assert_eq!(got, fix, "{field} {given}");
    }
}

/// 버릴 요소 하나뿐이면 시안 실패, 다른 요소가 있으면 그 요소만 버린다.
#[test]
fn unusable_elements_are_dropped_and_empty_design_fails() {
    for bad in [
        el("video", json!({})),
        el("image", json!({ "attachment": 0 })),
        el("image", json!({ "attachment": 2 })),
        el("image", json!({ "attachment": -1 })),
        el("image", json!({ "attachment": "1" })),
        el("image", json!({ "attachment": null })),
        el("image", json!({ "attachment": null, "logo": 2 })),
        el("shape", json!({ "geom": "star" })),
        el("shape", json!({ "geom": "path" })),
        el("shape", json!({ "geom": "path", "d": "M".repeat(10001) })),
        el("shape", json!({ "geom": "path", "d": "M0 0\"/><script>" })),
    ] {
        let alone = run(json!([bad])).map(|_| ());
        assert_eq!(alone, Err(WireError::NoElements), "{bad}");
        let (d, got) = run(json!([bad, el("text", json!({}))])).unwrap();
        assert_eq!(d["elements"].as_array().unwrap().len(), 1, "{bad}");
        assert_eq!(got, fixes(1, 0, 0, 0), "{bad}");
    }
    assert_eq!(run(json!([])).map(|_| ()), Err(WireError::NoElements));
    assert_eq!(WireError::NoElements.stage(), "normalize");
}

/// AI 는 설명을 못 쓴다(F7-3): 와이어에 `aiNote` 가 와도 첨부·로고 이미지에 없다.
#[test]
fn ai_images_have_no_ai_note() {
    let note = json!({ "aiNote": "AI 가 쓴 설명" });
    let logo = el(
        "image",
        json!({ "attachment": null, "logo": 1, "aiNote": "x" }),
    );
    let (d, _) = run(json!([el("image", note), logo])).unwrap();
    for e in d["elements"].as_array().unwrap() {
        assert_eq!(e.get("aiNote"), None, "{e}");
    }
}

#[test]
fn element_count_limit() {
    let many = |n: usize| run(Value::from(vec![el("text", json!({})); n])).map(|_| ());
    assert_eq!(many(500), Ok(()));
    assert_eq!(many(501), Err(WireError::TooManyElements));
    assert_eq!(WireError::TooManyElements.stage(), "normalize");
}

#[test]
fn bad_background_becomes_white() {
    let draft = json!({ "background": "blue", "elements": [el("text", json!({}))] });
    let draft = serde_json::from_value(draft).unwrap();
    let (design, got) = from_ai(&draft, &preset(), &[], 0).unwrap();
    assert_eq!(design.canvas.background, "#FFFFFF");
    assert_eq!(got, fixes(0, 0, 1, 0));
}
