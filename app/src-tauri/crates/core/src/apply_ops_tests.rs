// apply_ops 테스트(apply_ops.rs 의 `mod tests`): F5 정책 표대로 고친 수정 결과가 validate_design 을 통과한다.
use super::*;
use crate::{parse_ops, validate_design};
use serde_json::{json, Value};

const OPS: &str = include_str!("../../../../shared/fixtures/ai-wire/edit-ops.json");
const LOOSE: &str = include_str!("../../../../shared/fixtures/ai-wire/edit-loose.json");
/// 이미 있는 ID(…41)와 겹친다 — 새 ID 는 다음 빈 값(…42)부터.
const SEED: u32 = 0x0a1b_2c41;
const PATH: &str = "0a1b2c41";
const IMAGE: &str = "0a1b2c40";
const RECT: &str = "0a1b2c3f";
const TITLE: &str = "0a1b2c3d";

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

/// 공통 상자 + 종류별 칸.
fn el(id: &str, kind: &str, props: Value) -> Value {
    let mut e = json!({ "id": id, "kind": kind, "x": 10, "y": 20, "w": 300, "h": 100,
        "rotation": 0.0 });
    let map = e.as_object_mut().unwrap();
    map.extend(props.as_object().unwrap().clone());
    e
}

fn text(id: &str) -> Value {
    let props = json!({ "text": "봄 세일", "font": { "family": "Pretendard", "weight": 400 },
        "size": 72, "color": "#111111", "align": "left", "lineHeight": 1.25 });
    el(id, "text", props)
}

fn design() -> Value {
    let rect = json!({ "geom": "rect", "radius": 4, "fill": "#222222",
        "stroke": { "color": "#333333", "width": 2 } });
    let image = json!({ "src": key("a"), "fit": "cover", "aiNote": "빨간 운동화 정면" });
    let path = json!({ "geom": "path", "d": "M0 0 L300 100", "fill": null, "stroke": null });
    let elements = [
        text(TITLE),
        text("0a1b2c3e"),
        el(RECT, "shape", rect),
        el(IMAGE, "image", image),
        el(PATH, "shape", path),
    ];
    json!({ "v": 1, "canvas": { "w": 1080, "h": 1920, "background": "#FFFFFF" },
        "elements": elements })
}

/// 첨부 1개로 적용한다. 결과는 항상 `validate_design` 을 통과해야 한다.
fn apply_to(design: Value, ops: &str) -> (Value, OpsApplied) {
    let design = serde_json::from_value(design).unwrap();
    let ops = parse_ops(ops).unwrap();
    let (after, got) = apply_ops(design, &ops, &preset(), &[key("a")], SEED);
    assert_eq!(validate_design(&after, &preset()), vec![]);
    (serde_json::to_value(after).unwrap(), got)
}

fn apply(ops: Value) -> (Value, OpsApplied) {
    apply_to(design(), &json!({ "ops": ops }).to_string())
}

fn set(id: &str, props: Value) -> Value {
    json!({ "op": "set", "id": id, "props": props })
}

fn count(applied: usize, skipped: usize, fixes: AiFixes) -> OpsApplied {
    OpsApplied {
        applied,
        skipped,
        fixes,
    }
}

fn fixes(clamped: usize, recolored: usize, truncated: usize) -> AiFixes {
    AiFixes {
        dropped: 0,
        clamped,
        recolored,
        truncated,
    }
}

fn element(d: &Value, id: &str) -> Value {
    let els = d["elements"].as_array().unwrap();
    els.iter()
        .find(|e| e["id"] == id)
        .cloned()
        .unwrap_or_default()
}

fn ids(d: &Value) -> Vec<&Value> {
    d["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["id"])
        .collect()
}

#[test]
fn fixture_ops_apply_in_order() {
    let (d, got) = apply_to(design(), OPS);
    assert_eq!(got, count(4, 0, AiFixes::default()));
    let want = ["0a1b2c3d", "0a1b2c42", "0a1b2c3e", "0a1b2c40", "0a1b2c41"];
    assert_eq!(ids(&d), want);
    assert_eq!(element(&d, TITLE)["size"], 96);
    assert_eq!(element(&d, "0a1b2c3e")["color"], "#E60012");
    assert_eq!(element(&d, "0a1b2c42")["fill"], "#FFE600");

    // 모르는 칸(aiNote·font)은 무시, 새 텍스트는 본문 폰트, above 없으면 맨 위.
    let (d, got) = apply_to(design(), LOOSE);
    assert_eq!(got, count(3, 0, AiFixes::default()));
    let added = &d["elements"][4];
    assert_eq!(
        (&added["id"], &added["text"]),
        (&json!("0a1b2c42"), &json!("9,900원"))
    );
    assert_eq!(
        added["font"],
        json!({ "family": "Pretendard", "weight": 400 })
    );
    assert_eq!(element(&d, TITLE).get("aiNote"), None);
}

#[test]
fn set_values_are_fixed_by_policy() {
    let long = "가".repeat(501);
    for (id, field, given, want, fix) in [
        (TITLE, "x", json!(-1e300), json!(-16384), fixes(1, 0, 0)),
        (TITLE, "h", json!(0), json!(1), fixes(1, 0, 0)),
        (TITLE, "size", json!(2001), json!(2000), fixes(1, 0, 0)),
        (TITLE, "lineHeight", json!(3.01), json!(3.0), fixes(1, 0, 0)),
        (TITLE, "rotation", json!(-15), json!(345.0), fixes(0, 0, 0)),
        (
            TITLE,
            "color",
            json!("#abcdef"),
            json!("#ABCDEF"),
            fixes(0, 0, 0),
        ),
        (
            TITLE,
            "color",
            json!("red"),
            json!("#000000"),
            fixes(0, 1, 0),
        ),
        (
            TITLE,
            "text",
            json!(long),
            json!("가".repeat(500)),
            fixes(0, 0, 1),
        ),
        (
            TITLE,
            "align",
            json!("center"),
            json!("center"),
            fixes(0, 0, 0),
        ),
        (RECT, "radius", json!(-5), json!(0), fixes(1, 0, 0)),
        (
            RECT,
            "fill",
            json!("#abc"),
            json!("#CCCCCC"),
            fixes(0, 1, 0),
        ),
        (
            IMAGE,
            "fit",
            json!("contain"),
            json!("contain"),
            fixes(0, 0, 0),
        ),
    ] {
        let (d, got) = apply(json!([set(id, json!({ field: given }))]));
        assert_eq!(element(&d, id)[field], want, "{field} {given}");
        assert_eq!(got, count(1, 0, fix), "{field} {given}");
    }
    // 선 색은 기존 굵기를 지키고, 없던 선은 굵기 1로 생긴다. strokeWidth 는 clamp.
    let (d, _) = apply(json!([set(RECT, json!({ "stroke": "#12345g" }))]));
    let want = json!({ "color": "#CCCCCC", "width": 2 });
    assert_eq!(element(&d, RECT)["stroke"], want);
    let (d, got) = apply(json!([set(
        PATH,
        json!({ "stroke": "#00ff00", "strokeWidth": 1e9 })
    )]));
    let want = json!({ "color": "#00FF00", "width": 32768 });
    assert_eq!(element(&d, PATH)["stroke"], want);
    assert_eq!(got.fixes, fixes(1, 0, 0));
}

/// 틀린 타입·모르는 enum 값·그 종류에 없는 칸·길이 초과·허용 밖 글자의 path `d` 는 그 칸만 무시한다.
#[test]
fn wrong_values_leave_the_field_unchanged() {
    let long_d = "M".repeat(10_001);
    for (id, props) in [
        (
            TITLE,
            json!({ "text": 7, "color": 255, "size": "크게", "x": "1" }),
        ),
        (
            TITLE,
            json!({ "text": { "a": 1 }, "color": ["#FF0000"], "lineHeight": "2" }),
        ),
        (
            TITLE,
            json!({ "text": ["봄"], "align": "justify", "rotation": {}, "w": [1] }),
        ),
        (
            TITLE,
            json!({ "fill": "#FF0000", "d": "M1 1", "radius": 3, "fit": "fill" }),
        ),
        (
            RECT,
            json!({ "fill": 7, "stroke": {}, "radius": "9", "d": "M1 1" }),
        ),
        (RECT, json!({ "text": "봄", "size": 9, "color": "#FF0000" })),
        (
            IMAGE,
            json!({ "fit": "zoom", "text": "봄", "aiNote": "AI 가 바꾼 설명" }),
        ),
        (PATH, json!({ "d": 7, "radius": 3, "strokeWidth": 9 })),
        (PATH, json!({ "d": long_d })),
        (PATH, json!({ "d": "M0 0\"/><script>" })),
    ] {
        let (d, got) = apply(json!([set(id, props.clone())]));
        assert_eq!(element(&d, id), element(&design(), id), "{props}");
        assert_eq!(got, count(1, 0, AiFixes::default()), "{props}");
    }
    let (d, _) = apply(json!([set(PATH, json!({ "d": "M5 5 L10 10" }))]));
    assert_eq!(element(&d, PATH)["d"], "M5 5 L10 10");
}

/// path 의 w·h 를 바꿔도 d 는 그대로(F6), 이미지 설명은 AI 가 못 바꾼다(F7-3).
#[test]
fn path_box_keeps_d_and_image_keeps_ai_note() {
    let (d, got) = apply(json!([
        set(PATH, json!({ "w": 900, "h": 30 })),
        set(IMAGE, json!({ "w": 500, "aiNote": "AI 가 쓴 설명" })),
    ]));
    assert_eq!(got, count(2, 0, AiFixes::default()));
    let path = element(&d, PATH);
    assert_eq!((&path["w"], &path["h"]), (&json!(900), &json!(30)));
    assert_eq!(path["d"], "M0 0 L300 100");
    let image = element(&d, IMAGE);
    assert_eq!(image["w"], 500);
    assert_eq!(image["aiNote"], "빨간 운동화 정면");
}

#[test]
fn missing_ids_are_skipped() {
    let rect = json!({ "kind": "shape", "x": 0, "y": 0, "w": 1, "h": 1, "geom": "rect" });
    let (d, got) = apply(json!([
        set("ffffffff", json!({ "size": 9 })),
        { "op": "remove", "id": "ffffffff" },
        { "op": "add", "element": rect, "above": "ffffffff" },
        { "op": "remove", "id": TITLE },
        set(TITLE, json!({ "size": 9 })),
    ]));
    assert_eq!(got, count(1, 4, AiFixes::default()));
    assert_eq!(ids(&d), ["0a1b2c3e", RECT, IMAGE, PATH]);
}

/// 첨부·로고 번호 범위 밖·모르는 kind 는 버리고(skipped), 새 ID 는 시드부터 시안에 없는 값.
#[test]
fn add_drops_unusable_elements_and_uses_seed_ids() {
    let image = |attachment: Value, logo: Value| {
        let e = json!({ "kind": "image", "x": 0, "y": 0, "w": 10, "h": 10,
            "attachment": attachment, "logo": logo, "aiNote": "x" });
        json!({ "op": "add", "element": e })
    };
    let (d, got) = apply(json!([
        image(json!(2), json!(null)),
        image(json!(0), json!(null)),
        image(json!(null), json!(2)),
        { "op": "add", "element": { "kind": "video" } },
        image(json!(1), json!(null)),
        image(json!(null), json!(1)),
    ]));
    assert_eq!(got, count(2, 4, AiFixes::default()));
    // 버린 add 도 시드를 하나씩 쓴다(생성 응답과 같다): …42~45 를 지나 …46·…47.
    let added = &d["elements"].as_array().unwrap()[5..];
    let want = [("0a1b2c46", key("a")), ("0a1b2c47", key("b"))];
    for (e, (id, src)) in added.iter().zip(want) {
        assert_eq!((&e["id"], &e["src"]), (&json!(id), &json!(src)));
        assert_eq!(e.get("aiNote"), None);
    }
    assert_eq!(added.len(), 2);
}

#[test]
fn add_beyond_elements_max_is_skipped() {
    let max = design_limits().elements_max;
    let mut full = design();
    let filler = |i: usize| text(&format!("{i:08x}"));
    full["elements"] = (0..max).map(filler).collect();
    let rect = json!({ "kind": "shape", "x": 0, "y": 0, "w": 1, "h": 1, "geom": "rect" });
    let add = json!({ "op": "add", "element": rect });
    let ops = json!({ "ops": [{ "op": "remove", "id": "00000000" }, add, add] });
    let (d, got) = apply_to(full, &ops.to_string());
    assert_eq!(got, count(2, 1, AiFixes::default()));
    assert_eq!(d["elements"].as_array().unwrap().len(), max);
}
