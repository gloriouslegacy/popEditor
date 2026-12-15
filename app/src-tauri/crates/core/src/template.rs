//! 템플릿 저장 형식 — design-format.md F3. 범위 검사는 validate 에서 한다.

use serde::{Deserialize, Serialize};

use crate::migrate::{Format, Step};
use crate::refit::scale_element;
use crate::{Design, ElementKind, Role};

/// `templates/<id>.json` 한 개. `design.canvas` 는 기준 크기, 텍스트는 자리표시 문구,
/// 이미지는 `src: null`(로고도 자리 + role logo). 템플릿은 자산을 갖지 않는다.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Template {
    /// 형식 버전(F6). 없으면 역직렬화 실패.
    pub v: u32,
    /// 16 hex. 기본 템플릿은 `builtin-*`.
    pub id: String,
    pub name: String,
    pub design: Design,
}

impl Format for Template {
    const STEPS: &'static [Step] = &[];
}

/// 저장 전 정규화(F3): 이름 앞뒤 공백 제거, 시안 색 HEX 대문자(F2).
pub fn normalize_template(t: &mut Template) {
    t.name = t.name.trim().to_string();
    t.design.canvas.background.make_ascii_uppercase();
    for el in &mut t.design.elements {
        match &mut el.kind {
            ElementKind::Text(t) => t.color.make_ascii_uppercase(),
            ElementKind::Image(_) => {}
            ElementKind::Shape(s) => {
                let stroke = s.stroke.iter_mut().map(|k| &mut k.color);
                let colors = s.fill.iter_mut().chain(stroke);
                colors.for_each(|c| c.make_ascii_uppercase());
            }
        }
    }
}

/// role 별 자리표시 문구(F4). 글은 앱이 저장 때 화면 언어로 채운다(F14 — core 는 문구 카탈로그를 모름).
pub struct Placeholders<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub body: &'a str,
    pub price: &'a str,
    pub required: &'a str,
    /// role 없음·그 밖 role.
    pub text: &'a str,
}

impl Placeholders<'_> {
    fn for_role(&self, role: &Option<Role>) -> &str {
        match role {
            Some(Role::Title) => self.title,
            Some(Role::Subtitle) => self.subtitle,
            Some(Role::Body) => self.body,
            Some(Role::Price) => self.price,
            Some(Role::Required) => self.required,
            _ => self.text,
        }
    }
}

#[cfg(test)]
pub(crate) const TEST_PLACEHOLDERS: Placeholders<'static> = Placeholders {
    title: "제목",
    subtitle: "부제목",
    body: "본문",
    price: "가격",
    required: "필수 문구",
    text: "텍스트",
};

/// 시안으로 내 템플릿을 만든다(F4): 텍스트는 role 별 자리표시 문구, 이미지는 `src: null`, 배치·스타일·도형은 그대로.
pub fn from_design(id: String, name: String, mut design: Design, ph: &Placeholders) -> Template {
    for el in &mut design.elements {
        match &mut el.kind {
            ElementKind::Text(t) => t.text = ph.for_role(&el.role).to_owned(),
            ElementKind::Image(i) => {
                i.src = None;
                i.ai_note = None;
            }
            ElementKind::Shape(_) => {}
        }
    }
    Template {
        v: Template::STEPS.len() as u32 + 1,
        id,
        name,
        design,
    }
}

/// 템플릿 시안을 캔버스 w×h 에 맞춘다: 상자는 축별 비율, 글자 크기·선 굵기·모서리 반지름은 작은 비율.
/// 회전한 요소는 상자 축이 캔버스 축과 달라 중심만 축별로 옮기고 크기는 작은 비율로 맞춘다. 같은 크기면 입력 그대로다.
pub fn fit_to(mut design: Design, w: u32, h: u32) -> Design {
    if (w, h) == (design.canvas.w, design.canvas.h) {
        return design;
    }
    let sx = f64::from(w) / f64::from(design.canvas.w);
    let sy = f64::from(h) / f64::from(design.canvas.h);
    let s = sx.min(sy);
    for el in &mut design.elements {
        if el.rotation == 0.0 {
            scale_element(el, (sx, sy), (0.0, 0.0));
        } else {
            let cx = f64::from(el.x) + f64::from(el.w) / 2.0;
            let cy = f64::from(el.y) + f64::from(el.h) / 2.0;
            scale_element(el, (s, s), (cx * (sx - s), cy * (sy - s)));
        }
    }
    design.canvas.w = w;
    design.canvas.h = h;
    design
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrate::{read, MigrateError};
    use serde_json::{json, Value};

    const BASIC: &str = include_str!("../../../../shared/fixtures/template/v1/basic.json");

    fn basic() -> Value {
        serde_json::from_str(BASIC).unwrap()
    }

    #[test]
    fn basic_fixture_round_trips_as_current_format() {
        let loaded = read::<Template>(basic()).unwrap();
        assert_eq!(loaded.migrated_from, None);
        assert_eq!(serde_json::to_value(&loaded.value).unwrap(), basic());
    }

    #[test]
    fn newer_v_cannot_be_opened() {
        let mut json = basic();
        json["v"] = Value::from(2);
        assert!(matches!(
            read::<Template>(json),
            Err(MigrateError::Newer { v: 2 })
        ));
    }

    #[test]
    fn missing_v_is_bad_version() {
        let mut json = basic();
        json.as_object_mut().unwrap().remove("v");
        assert!(matches!(
            read::<Template>(json),
            Err(MigrateError::BadVersion)
        ));
    }

    #[test]
    fn normalize_trims_name_and_uppercases_colors() {
        let json = |name: &str, c: &str| {
            json!({ "v": 1, "id": "a0b1c2d3e4f50617", "name": name, "design": { "v": 1,
                "canvas": { "w": 100, "h": 100, "background": c },
                "elements": [
                    { "id": "00000001", "kind": "text", "x": 0, "y": 0, "w": 9, "h": 9, "rotation": 0.0,
                        "text": "abc", "size": 10, "color": c, "align": "left", "lineHeight": 1.5,
                        "font": { "family": "Pretendard", "weight": 400 } },
                    { "id": "00000002", "kind": "shape", "x": 0, "y": 0, "w": 9, "h": 9, "rotation": 0.0,
                        "geom": "ellipse", "fill": c, "stroke": { "color": c, "width": 1 } },
                ] } })
        };
        let mut t: Template = serde_json::from_value(json("  봄 v2 ", "#abCdef")).unwrap();
        normalize_template(&mut t);
        assert_eq!(serde_json::to_value(t).unwrap(), json("봄 v2", "#ABCDEF"));
    }

    #[test]
    fn t4_2_from_design_keeps_layout_and_blanks_content() {
        let before: Value = serde_json::from_str(include_str!(
            "../../../../shared/fixtures/design/v1/basic.json"
        ))
        .unwrap();
        let design = serde_json::from_value(before.clone()).unwrap();
        let t = from_design(
            "a0b1c2d3e4f50617".into(),
            "봄세일".into(),
            design,
            &TEST_PLACEHOLDERS,
        );
        assert_eq!((t.v, &*t.id, &*t.name), (1, "a0b1c2d3e4f50617", "봄세일"));
        let mut want = before;
        want["elements"][0]["src"] = Value::Null;
        want["elements"][2]["text"] = "제목".into();
        want["elements"][3]["text"] = "가격".into();
        assert_eq!(serde_json::to_value(&t.design).unwrap(), want);
    }

    #[test]
    fn from_design_drops_image_ai_note() {
        let mut before: Value = serde_json::from_str(include_str!(
            "../../../../shared/fixtures/design/v1/basic.json"
        ))
        .unwrap();
        before["elements"][0]["aiNote"] = "빨간 운동화 정면".into();
        let t = from_design(
            "a0b1c2d3e4f50617".into(),
            "봄".into(),
            serde_json::from_value(before).unwrap(),
            &TEST_PLACEHOLDERS,
        );
        let got = serde_json::to_value(&t).unwrap();
        assert_eq!(got["design"]["elements"][0].get("aiNote"), None);
    }

    /// 1000×2000 캔버스의 요소 하나(x 100, y 200, w 300, h 400)를 `w`×`h` 에 맞춘 결과.
    fn fitted(props: Value, w: u32, h: u32) -> Value {
        let mut el =
            json!({ "id": "00000001", "x": 100, "y": 200, "w": 300, "h": 400, "rotation": 0.0 });
        let map = el.as_object_mut().unwrap();
        map.extend(props.as_object().unwrap().clone());
        let design = json!({ "v": 1, "canvas": { "w": 1000, "h": 2000, "background": "#FFFFFF" },
            "elements": [el] });
        let out = fit_to(serde_json::from_value(design).unwrap(), w, h);
        assert_eq!((out.canvas.w, out.canvas.h), (w, h));
        serde_json::to_value(&out.elements[0]).unwrap()
    }

    fn frame(e: &Value) -> [i64; 4] {
        ["x", "y", "w", "h"].map(|k| e[k].as_i64().unwrap())
    }

    #[test]
    fn t4_2_fit_to_scales_boxes_per_axis() {
        let image = |rotation: f64| json!({ "kind": "image", "src": null, "rotation": rotation });
        for (rotation, w, h, want) in [
            (0.0, 1000, 2000, [100, 200, 300, 400]),
            (0.0, 2000, 1000, [200, 100, 600, 200]),
            (0.0, 500, 4000, [50, 400, 150, 800]),
            // 회전: 중심 (250, 400) → (500, 200), 크기는 0.5 배.
            (90.0, 2000, 1000, [425, 100, 150, 200]),
        ] {
            let got = fitted(image(rotation), w, h);
            assert_eq!(frame(&got), want, "{rotation} {w}x{h}");
        }
    }

    #[test]
    fn t4_2_fit_to_uses_smaller_ratio_for_text_stroke_radius() {
        let text = json!({ "kind": "text", "text": "제목", "size": 96, "color": "#111111",
            "font": { "family": "Pretendard", "weight": 700 }, "align": "left", "lineHeight": 1.5 });
        let got = fitted(text, 2000, 1000);
        assert_eq!(
            (&got["size"], &got["lineHeight"]),
            (&json!(48), &json!(1.5))
        );
        let rect = json!({ "kind": "shape", "geom": "rect", "radius": 20, "fill": null,
            "stroke": { "color": "#000000", "width": 4 } });
        let got = fitted(rect, 2000, 1000);
        assert_eq!(
            (&got["radius"], &got["stroke"]["width"]),
            (&json!(10), &json!(2))
        );
    }

    #[test]
    fn t4_2_fit_to_scales_path_per_axis() {
        let d = "M10 10H20V20c1 2 3 4 5 6A10 10 0 0 1 30 30Z";
        let path = json!({ "kind": "shape", "geom": "path", "d": d, "fill": null, "stroke": null });
        let got = fitted(path, 2000, 1000);
        assert_eq!(got["d"], "M20 5H40V10c2 1 6 2 10 3A20 5 0 0 1 60 15Z");
    }
}
