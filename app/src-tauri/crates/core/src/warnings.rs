//! 시안 경고 배지 — spec F5(필수 문구 누락·안전 여백 침범)·F8(안전 여백 밖 침범 표시). 저장은 막지 않는다.
//! 안전 여백 판정은 화면(domain safeArea)에도 있다 — 공유 fixture `app/shared/fixtures/safe-area/` 로 같은 결과를 검사.

use serde::Serialize;

use crate::{Design, Element, ElementKind, Preset, Role, SafeMargin};

/// 부동소수 오차 허용(px). 90°·180° 회전의 sin·cos 잔차가 꼭 맞는 상자를 침범으로 만들지 않게 한다.
const EPS_PX: f64 = 1e-6;

/// 화면에 나가는 시안 경고 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DesignWarning {
    /// 프리셋 필수 문구(`text`)가 어느 텍스트 요소에도 그대로 들어 있지 않음.
    RequiredMissing { text: String },
    /// 요소(`id`)의 회전 상자가 안전 여백 안쪽 사각형 밖으로 나감. 경계에 닿는 것은 안쪽.
    SafeMargin { id: String },
}

/// 필수 문구 누락(브랜드 킷 순서) 다음 안전 여백 침범(겹침 순서). 문구는 부분 문자열로 찾는다.
pub fn design_warnings(d: &Design, preset: &Preset) -> Vec<DesignWarning> {
    let texts: Vec<&str> = d
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    let missing = preset
        .brand
        .required_texts
        .iter()
        .filter(|req| !texts.iter().any(|t| t.contains(req.as_str())))
        .map(|req| DesignWarning::RequiredMissing { text: req.clone() });
    let outside = d
        .elements
        .iter()
        .filter(|e| violates_safe_area(e, d.canvas.w, d.canvas.h, &preset.safe_margin))
        .map(|e| DesignWarning::SafeMargin { id: e.id.clone() });
    missing.chain(outside).collect()
}

/// 상자 중심 기준으로 회전한 상자의 외접 사각형이 안쪽 사각형을 벗어나면 true.
/// role `background`(캔버스를 덮는 배경)는 판정하지 않는다(spec F5 가정).
fn violates_safe_area(e: &Element, canvas_w: u32, canvas_h: u32, m: &SafeMargin) -> bool {
    if matches!(e.role, Some(Role::Background)) {
        return false;
    }
    let (w, h) = (f64::from(e.w), f64::from(e.h));
    let (cx, cy) = (f64::from(e.x) + w / 2.0, f64::from(e.y) + h / 2.0);
    let (sin, cos) = e.rotation.to_radians().sin_cos();
    let half_x = ((w * cos).abs() + (h * sin).abs()) / 2.0;
    let half_y = ((w * sin).abs() + (h * cos).abs()) / 2.0;
    cx - half_x < f64::from(m.left) - EPS_PX
        || cy - half_y < f64::from(m.top) - EPS_PX
        || cx + half_x > f64::from(canvas_w) - f64::from(m.right) + EPS_PX
        || cy + half_y > f64::from(canvas_h) - f64::from(m.bottom) + EPS_PX
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const BASIC: &str = include_str!("../../../../shared/fixtures/design/v1/basic.json");
    const SAFE_AREA: &str = include_str!("../../../../shared/fixtures/safe-area/cases.json");

    fn preset(required: &[&str]) -> Preset {
        serde_json::from_value(json!({
            "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
            "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
            "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
            "brand": { "logos": [], "colors": [],
                "titleFont": { "family": "Pretendard", "weight": 700 },
                "bodyFont": { "family": "Pretendard", "weight": 400 },
                "requiredTexts": required, "requiredTextPlacement": "bottomMargin" },
            "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 },
            "logoAnchor": "none"
        }))
        .unwrap()
    }

    #[test]
    fn safe_area_fixture_table() {
        let table: Value = serde_json::from_str(SAFE_AREA).unwrap();
        let margin: SafeMargin = serde_json::from_value(table["safeMargin"].clone()).unwrap();
        let (cw, ch) = (&table["canvas"]["w"], &table["canvas"]["h"]);
        let (cw, ch) = (cw.as_u64().unwrap() as u32, ch.as_u64().unwrap() as u32);
        for case in table["cases"].as_array().unwrap() {
            let mut el = case.clone();
            el["id"] = "00000000".into();
            el["kind"] = "shape".into();
            el["geom"] = "ellipse".into();
            el["fill"] = Value::Null;
            el["stroke"] = Value::Null;
            let el: Element = serde_json::from_value(el).unwrap();
            let want = case["violates"].as_bool().unwrap();
            assert_eq!(
                violates_safe_area(&el, cw, ch, &margin),
                want,
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn t5_6_required_text_missing_and_safe_margin() {
        let design: Design = serde_json::from_str(BASIC).unwrap();
        let got = design_warnings(&design, &preset(&["봄 시즌", "문의 1588-0000"]));
        let want = vec![
            DesignWarning::RequiredMissing {
                text: "문의 1588-0000".into(),
            },
            // 가격 요소는 x=-20 에 12.5° 회전 — 캔버스 왼쪽 밖.
            DesignWarning::SafeMargin {
                id: "c0ffee01".into(),
            },
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn t5_6_required_text_only_counts_text_elements() {
        let mut json: Value = serde_json::from_str(BASIC).unwrap();
        json["elements"][3]["x"] = 100.into();
        let design: Design = serde_json::from_value(json).unwrap();
        assert_eq!(design_warnings(&design, &preset(&["봄 시즌 세일"])), vec![]);
        let src = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
        let missing = vec![DesignWarning::RequiredMissing { text: src.into() }];
        assert_eq!(design_warnings(&design, &preset(&[src])), missing);
    }
}
