//! 브랜드 킷 반영 — spec F5(role 별 브랜드 폰트·로고 고정 위치). 순수 함수, `from_ai` 다음 `conform` 앞에서 부른다.

use crate::design::{Design, Element, ElementKind, Fit, FontRef, ImageProps, Role};
use crate::{LogoAnchor, Preset};

/// 고정 위치 로고 상자(contain): 폭 = 캔버스 짧은 변의 1/4, 높이 = 폭의 0.35배(spec F5).
/// 프리셋 미리보기(`Preview.tsx` 의 `logoRect`)와 같은 값·같은 f64 반올림이어야 한다.
const LOGO_SHORT_SIDE_DIVISOR: f64 = 4.0;
const LOGO_HEIGHT_RATIO: f64 = 0.35;

/// 제목은 제목 폰트, 나머지 텍스트는 본문 폰트. 브랜드 로고 이미지는 role 을 logo 로 맞춘다.
/// 로고 고정 위치가 있으면 AI 가 놓은 브랜드 로고를 모두 빼고 첫 로고 하나만 그 위치 맨 위에 놓는다.
/// 이때 요소가 하나 늘 수 있다 — 개수 상한은 `conform` 이 본다.
pub fn apply_brand(mut design: Design, preset: &Preset) -> Design {
    let brand = &preset.brand;
    for el in &mut design.elements {
        match &mut el.kind {
            ElementKind::Text(t) => {
                let font = match el.role {
                    Some(Role::Title) => &brand.title_font,
                    _ => &brand.body_font,
                };
                t.font = FontRef {
                    family: font.family.clone(),
                    weight: font.weight,
                };
            }
            ElementKind::Image(i) if is_brand_logo(i, preset) => el.role = Some(Role::Logo),
            _ => {}
        }
    }
    if let (Some(key), Some((x, y, w, h))) = (brand.logos.first(), anchored_box(preset)) {
        design
            .elements
            .retain(|e| !matches!(&e.kind, ElementKind::Image(i) if is_brand_logo(i, preset)));
        let logo = Element {
            id: free_id(&design.elements),
            role: Some(Role::Logo),
            x,
            y,
            w,
            h,
            rotation: 0.0,
            kind: logo_image(key),
        };
        design.elements.push(logo);
    }
    design
}

pub(crate) fn is_brand_logo(image: &ImageProps, preset: &Preset) -> bool {
    let logos = &preset.brand.logos;
    image.src.as_ref().is_some_and(|key| logos.contains(key))
}

pub(crate) fn logo_image(key: &str) -> ElementKind {
    ElementKind::Image(ImageProps {
        src: Some(key.to_string()),
        fit: Fit::Contain,
        ai_note: None,
    })
}

/// 시안 안에서 안 쓰는 가장 작은 ID.
pub(crate) fn free_id(elements: &[Element]) -> String {
    let mut n = 0u32;
    while elements.iter().any(|e| e.id == format!("{n:08x}")) {
        n += 1;
    }
    format!("{n:08x}")
}

/// 안전 여백 안쪽에 붙인 로고 상자 (x, y, w, h). 안쪽이 좁으면 거기에 맞추고, 안쪽이 없어도 1px 은 둔다. none 이면 None.
fn anchored_box(p: &Preset) -> Option<(i32, i32, u32, u32)> {
    use LogoAnchor::{Bc, Bl, Br, None as Free, Tl, Tr};
    let m = &p.safe_margin;
    let inner_w = p.w.saturating_sub(m.left + m.right);
    let inner_h = p.h.saturating_sub(m.top + m.bottom);
    let fit = |v: f64, inner: u32| (v.round() as u32).min(inner).max(1);
    let w = fit(f64::from(p.w.min(p.h)) / LOGO_SHORT_SIDE_DIVISOR, inner_w);
    let h = fit(f64::from(w) * LOGO_HEIGHT_RATIO, inner_h);
    let x = match p.logo_anchor {
        Free => return None,
        Tl | Bl => m.left,
        Tr | Br => m.left + inner_w.saturating_sub(w),
        Bc => m.left + inner_w.saturating_sub(w) / 2,
    };
    let y = match p.logo_anchor {
        Tl | Tr => m.top,
        _ => m.top + inner_h.saturating_sub(h),
    };
    Some((x as i32, y as i32, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{design_warnings, validate_design, SafeMargin};
    use serde_json::{json, Value};

    fn key(c: &str) -> String {
        format!("{}.png", c.repeat(64))
    }

    /// 1080×1920, 로고 b·c, 안전 여백 위 100·아래 50·왼쪽 40·오른쪽 20.
    fn preset(anchor: &str, logos: &[String]) -> Preset {
        serde_json::from_value(json!({
            "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
            "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
            "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
            "brand": { "logos": logos, "colors": [],
                "titleFont": { "family": "Noto Serif KR", "weight": 900 },
                "bodyFont": { "family": "Pretendard", "weight": 400 },
                "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
            "safeMargin": { "top": 100, "bottom": 50, "left": 40, "right": 20 },
            "logoAnchor": anchor
        }))
        .unwrap()
    }

    fn image(id: &str, role: Value, src: String) -> Value {
        json!({ "id": id, "kind": "image", "role": role, "x": 300, "y": 300, "w": 50, "h": 60,
            "rotation": 0.0, "src": src, "fit": "cover" })
    }

    /// 브랜드를 적용한 요소들. 결과는 항상 `validate_design` 을 통과해야 한다.
    fn run(elements: Value, preset: &Preset) -> Vec<Value> {
        let design = json!({ "v": 1, "canvas": { "w": preset.w, "h": preset.h, "background": "#FFFFFF" },
            "elements": elements });
        let out = apply_brand(serde_json::from_value(design).unwrap(), preset);
        assert_eq!(validate_design(&out, preset), vec![]);
        let json = serde_json::to_value(out).unwrap();
        json["elements"].as_array().unwrap().clone()
    }

    #[test]
    fn title_gets_title_font_and_other_roles_body_font() {
        for (role, family, weight) in [
            (json!("title"), "Noto Serif KR", 900),
            (json!("subtitle"), "Pretendard", 400),
            (json!("price"), "Pretendard", 400),
            (Value::Null, "Pretendard", 400),
        ] {
            let text = json!([{ "id": "00000001", "kind": "text", "role": role, "x": 100, "y": 200,
                "w": 10, "h": 10, "rotation": 0.0, "text": "봄", "size": 10, "color": "#111111",
                "font": { "family": "X", "weight": 100 }, "align": "left" }]);
            let got = run(text, &preset("none", &[]));
            let want = json!({ "family": family, "weight": weight });
            assert_eq!(got[0]["font"], want, "{role}");
        }
    }

    #[test]
    fn t5_9_first_logo_goes_to_anchor_inside_safe_margin() {
        // 폭 270 = 1080 의 25%, 높이 95 = 270 × 0.35 반올림. 안전 영역 x 40~1060, y 100~1870.
        for (anchor, x, y) in [
            ("tl", 40, 100),
            ("tr", 790, 100),
            ("bl", 40, 1775),
            ("br", 790, 1775),
            ("bc", 415, 1775),
        ] {
            let p = preset(anchor, &[key("b"), key("c")]);
            // 첨부(a)는 role 이 logo 여도 남고, AI 가 놓은 브랜드 로고 둘은 빠진다.
            let ai = json!([
                image("00000000", json!("logo"), key("a")),
                image("00000001", json!("logo"), key("c")),
                image("00000002", Value::Null, key("b")),
            ]);
            let got = run(ai, &p);
            assert_eq!(got.len(), 2, "{anchor}");
            assert_eq!(got[0]["src"], json!(key("a")));
            let want = json!({ "id": "00000001", "kind": "image", "role": "logo", "x": x, "y": y,
                "w": 270, "h": 95, "rotation": 0.0, "src": key("b"), "fit": "contain" });
            assert_eq!(got[1], want, "{anchor}");
            let design = json!({ "v": 1, "canvas": { "w": 1080, "h": 1920, "background": "#FFFFFF" },
                "elements": [got[1]] });
            let design = serde_json::from_value(design).unwrap();
            assert_eq!(design_warnings(&design, &p), vec![], "{anchor}");
        }
    }

    #[test]
    fn t5_9_no_anchor_or_no_logo_keeps_positions() {
        let logo = json!([image("00000001", Value::Null, key("b"))]);
        let got = run(logo, &preset("none", &[key("b")]));
        assert_eq!(got, [image("00000001", json!("logo"), key("b"))]);
        let photo = json!([image("00000001", json!("product"), key("a"))]);
        let got = run(photo.clone(), &preset("tl", &[]));
        assert_eq!(json!(got), photo);
    }

    #[test]
    fn t5_9_logo_shrinks_to_narrow_safe_area() {
        // (안전 여백 [위, 아래, 왼쪽, 오른쪽], 로고 [x, y, w, h]). 높이는 줄어든 폭의 0.35배, 안쪽이 없으면 1px.
        for ([top, bottom, left, right], want) in [
            ([100, 50, 500, 520], [500, 100, 60, 21]),
            ([960, 920, 0, 0], [810, 960, 270, 40]),
            ([960, 960, 540, 540], [540, 960, 1, 1]),
        ] {
            let mut p = preset("tr", &[key("b")]);
            p.safe_margin = SafeMargin {
                top,
                bottom,
                left,
                right,
            };
            let got = run(json!([]), &p);
            assert_eq!(["x", "y", "w", "h"].map(|k| &got[0][k]), want);
        }
    }
}
