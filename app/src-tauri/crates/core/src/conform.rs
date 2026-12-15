//! 템플릿 구성 일치와 "배치가 다르다" 판정 — spec F4 완료 기준·F5 출력. 순수 함수, `apply_brand` 다음에 부른다.

use std::fmt;
use std::mem::{discriminant, Discriminant};

use crate::brand::{free_id, is_brand_logo, logo_image};
use crate::design::{Design, Element, ElementKind, Role};
use crate::validate_design::design_limits;
use crate::Preset;

/// 두 안의 배치가 다르다고 보는 차이 = 캔버스 해당 변의 %(spec F5).
const LAYOUT_DIFF_PERCENT: u64 = 5;

/// 템플릿 구성에 맞출 수 없는 시안. 그 시안만 버린다.
#[derive(Debug, PartialEq)]
pub enum ConformError {
    /// 템플릿의 텍스트 자리(필수 문구 제외) 중 채우지 못한 수.
    MissingText(usize),
    /// 맞춘 뒤 요소 수가 0 이거나 `elementsMax` 를 넘는다.
    ElementCount(usize),
}

impl fmt::Display for ConformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingText(n) => write!(f, "missing text slots: {n}"),
            Self::ElementCount(n) => write!(f, "bad element count: {n}"),
        }
    }
}

impl std::error::Error for ConformError {}

/// 시안을 템플릿(`fit_to` 로 같은 크기에 맞춘 것)의 구성에 맞추고 버린 요소 수를 함께 낸다.
/// - 텍스트: role 별로 순서대로 템플릿 자리와 짝지어 줄 간격을 따른다. 남는 텍스트는 버리되 브랜드 필수 문구가 든 것은
///   남긴다. 자리가 비면 실패(필수 문구 자리는 브랜드 킷에 따라 비어도 된다).
/// - 이미지: 템플릿 이미지 자리 수까지만, 빈 이미지(`src` 없음)는 버린다.
/// - 브랜드 로고: 템플릿 로고 자리 수(최소 1)까지. 하나도 없으면 첫 로고를 템플릿 첫 로고 자리에 넣는다.
/// - 도형은 그대로 둔다(장식은 AI 몫, 잘라내면 배치가 깨진다).
pub fn conform(
    mut design: Design,
    template: &Design,
    preset: &Preset,
) -> Result<(Design, usize), ConformError> {
    let brand = &preset.brand;
    let mut texts = Vec::new();
    let (mut images, mut logo_slots) = (0, Vec::new());
    for slot in &template.elements {
        match &slot.kind {
            ElementKind::Text(t) => texts.push((role_key(slot), t.line_height)),
            ElementKind::Image(_) if matches!(slot.role, Some(Role::Logo)) => logo_slots.push(slot),
            ElementKind::Image(_) => images += 1,
            ElementKind::Shape(_) => {}
        }
    }
    let logo_max = logo_slots.len().max(1);
    let mut logos = logo_max;
    let before = design.elements.len();
    design.elements.retain_mut(|el| {
        let role = role_key(el);
        match &mut el.kind {
            ElementKind::Text(t) => match texts.iter().position(|(r, _)| *r == role) {
                Some(i) => {
                    t.line_height = texts.remove(i).1;
                    true
                }
                None => brand.required_texts.iter().any(|r| t.text.contains(r)),
            },
            ElementKind::Image(i) if is_brand_logo(i, preset) => take(&mut logos),
            ElementKind::Image(i) => i.src.is_some() && take(&mut images),
            ElementKind::Shape(_) => true,
        }
    });
    let dropped = before - design.elements.len();
    let required = Some(discriminant(&Role::Required));
    let missing = texts.iter().filter(|(r, _)| *r != required).count();
    if missing > 0 {
        return Err(ConformError::MissingText(missing));
    }
    let no_logo = logos == logo_max;
    if let (true, Some(key), Some(slot)) = (no_logo, brand.logos.first(), logo_slots.first()) {
        let logo = logo_in_slot(key, slot, &design.elements);
        design.elements.push(logo);
    }
    match design.elements.len() {
        n if n == 0 || n > design_limits().elements_max => Err(ConformError::ElementCount(n)),
        _ => Ok((design, dropped)),
    }
}

/// 템플릿 로고 자리의 상자·회전을 그대로 쓰는 로고 요소.
fn logo_in_slot(key: &str, slot: &Element, elements: &[Element]) -> Element {
    Element {
        id: free_id(elements),
        role: Some(Role::Logo),
        kind: logo_image(key),
        ..*slot
    }
}

fn role_key(el: &Element) -> Option<Discriminant<Role>> {
    el.role.as_ref().map(discriminant)
}

/// 남은 자리가 있으면 하나 쓴다.
fn take(left: &mut usize) -> bool {
    let ok = *left > 0;
    *left -= usize::from(ok);
    ok
}

/// 같은 템플릿·같은 캔버스의 두 시안에서 요소 하나라도 X·Y·W·H 중 하나가 캔버스 해당 변의 5% 이상 다르면 true.
/// 요소는 종류·role 이 같은 것끼리 순서대로 짝짓고, 짝이 없는 요소는 보지 않는다.
pub fn layout_differs(a: &Design, b: &Design) -> bool {
    let far =
        |p: i64, q: i64, side: u32| p.abs_diff(q) * 100 >= u64::from(side) * LAYOUT_DIFF_PERCENT;
    let key = |e: &Element| (discriminant(&e.kind), role_key(e));
    let mut rest: Vec<&Element> = b.elements.iter().collect();
    a.elements.iter().any(|p| {
        let Some(i) = rest.iter().position(|q| key(q) == key(p)) else {
            return false;
        };
        let q = rest.remove(i);
        far(p.x.into(), q.x.into(), a.canvas.w)
            || far(p.y.into(), q.y.into(), a.canvas.h)
            || far(p.w.into(), q.w.into(), a.canvas.w)
            || far(p.h.into(), q.h.into(), a.canvas.h)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{apply_brand, fit_to, from_design, validate_design};
    use serde_json::{json, Value};

    const TEMPLATE: &str = include_str!("../../../../shared/fixtures/template/v1/basic.json");

    fn key(c: &str) -> String {
        format!("{}.png", c.repeat(64))
    }

    fn preset(anchor: &str, logos: &[String]) -> Preset {
        serde_json::from_value(json!({
            "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
            "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
            "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
            "brand": { "logos": logos, "colors": [],
                "titleFont": { "family": "Pretendard", "weight": 700 },
                "bodyFont": { "family": "Pretendard", "weight": 400 },
                "requiredTexts": ["문의 1588-0000"], "requiredTextPlacement": "bottomMargin" },
            "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 },
            "logoAnchor": anchor
        }))
        .unwrap()
    }

    fn design(elements: &[Value]) -> Design {
        let mut elements = elements.to_vec();
        for (i, e) in elements.iter_mut().enumerate() {
            e["id"] = format!("{i:08x}").into();
        }
        serde_json::from_value(json!({ "v": 1, "elements": elements,
            "canvas": { "w": 1080, "h": 1920, "background": "#FFFFFF" } }))
        .unwrap()
    }

    fn text(role: &str, text: &str) -> Value {
        json!({ "kind": "text", "role": role, "x": 0, "y": 0, "w": 100, "h": 100, "rotation": 0.0,
            "text": text, "size": 10, "color": "#111111", "align": "left",
            "font": { "family": "Pretendard", "weight": 400 } })
    }

    fn image(role: &str, src: Option<String>) -> Value {
        json!({ "kind": "image", "role": role, "x": 0, "y": 0, "w": 100, "h": 100,
            "rotation": 0.0, "src": src })
    }

    fn shape() -> Value {
        json!({ "kind": "shape", "role": "deco", "geom": "ellipse", "x": 0, "y": 0, "w": 9, "h": 9,
            "rotation": 0.0, "fill": "#FFCC00", "stroke": null })
    }

    /// 템플릿 fixture: 상품 자리 1·로고 자리 1(40, 40, 200×80)·제목·가격·배경 도형.
    fn template() -> Design {
        let t: crate::Template = serde_json::from_str(TEMPLATE).unwrap();
        t.design
    }

    /// 맞춘 요소를 `role:내용`(텍스트는 문구, 이미지는 키 첫 글자)으로 줄인 것과 버린 수.
    /// 성공한 시안은 항상 `validate_design` 을 통과해야 한다.
    fn run(els: &[Value], t: &Design, p: &Preset) -> Result<(Vec<String>, usize), ConformError> {
        let (out, dropped) = conform(design(els), t, p)?;
        assert_eq!(validate_design(&out, p), vec![]);
        let out = serde_json::to_value(out).unwrap();
        let brief = |e: &Value| {
            let body = e["text"].as_str().or(e["src"].as_str().map(|s| &s[..1]));
            format!("{}:{}", e["role"].as_str().unwrap(), body.unwrap_or(""))
        };
        let els = out["elements"].as_array().unwrap().iter().map(brief);
        Ok((els.collect(), dropped))
    }

    #[test]
    fn t4_2_composition_table() {
        let (title, price) = (text("title", "봄"), text("price", "9원"));
        let photo = |c: &str| image("product", Some(key(c)));
        let logo = |c: &str| image("logo", Some(key(c)));
        let none = preset("none", &[]);
        let brand = preset("none", &[key("b"), key("c")]);
        // (이름, AI 요소, 프리셋, 남는 요소, 버린 수)
        type Case<'a> = (&'a str, Vec<Value>, &'a Preset, &'a [&'a str], usize);
        let cases: [Case; 6] = [
            (
                "그대로",
                vec![photo("a"), title.clone(), price.clone()],
                &none,
                &["product:a", "title:봄", "price:9원"],
                0,
            ),
            (
                "남는 텍스트·이미지 버림, 도형 유지",
                vec![
                    photo("a"),
                    photo("d"),
                    shape(),
                    title.clone(),
                    text("title", "둘"),
                    text("body", "본문"),
                    price.clone(),
                    shape(),
                ],
                &none,
                &["product:a", "deco:", "title:봄", "price:9원", "deco:"],
                3,
            ),
            (
                "빈 이미지 자리 삭제",
                vec![image("product", None), title.clone(), price.clone()],
                &none,
                &["title:봄", "price:9원"],
                1,
            ),
            (
                "필수 문구가 든 텍스트는 자리가 없어도 유지",
                vec![
                    title.clone(),
                    price.clone(),
                    text("required", "문의 1588-0000"),
                    text("required", "지어낸 문구"),
                ],
                &none,
                &["title:봄", "price:9원", "required:문의 1588-0000"],
                1,
            ),
            (
                "로고는 자리 수까지",
                vec![logo("c"), logo("b"), title.clone(), price.clone()],
                &brand,
                &["logo:c", "title:봄", "price:9원"],
                1,
            ),
            (
                "로고가 없으면 첫 로고로 채움",
                vec![title.clone(), price.clone()],
                &brand,
                &["title:봄", "price:9원", "logo:b"],
                0,
            ),
        ];
        for (name, els, p, want, dropped) in cases {
            let want = want.iter().map(|s| s.to_string()).collect();
            assert_eq!(run(&els, &template(), p), Ok((want, dropped)), "{name}");
        }
    }

    #[test]
    fn t4_2_missing_text_slot_fails_except_required() {
        let p = preset("none", &[]);
        let only_title = [text("title", "봄"), text("title", "9원")];
        let got = run(&only_title, &template(), &p);
        assert_eq!(got, Err(ConformError::MissingText(1)));
        let t = design(&[text("title", "제목"), text("required", "필수 문구")]);
        let got = run(&only_title[..1], &t, &p);
        assert_eq!(got, Ok((vec!["title:봄".into()], 0)));
    }

    #[test]
    fn element_count_outside_limits_fails() {
        let no_text = design(&[image("logo", None)]);
        let got = run(&[text("title", "봄")], &no_text, &preset("none", &[]));
        assert_eq!(got, Err(ConformError::ElementCount(0)));
        // 로고를 채워 넣으면 상한을 하나 넘는다.
        let max = design_limits().elements_max;
        let got = run(&vec![shape(); max], &no_text, &preset("none", &[key("b")]));
        assert_eq!(got, Err(ConformError::ElementCount(max + 1)));
    }

    #[test]
    fn filled_logo_uses_template_slot_box() {
        let els = [text("title", "봄"), text("price", "9원")];
        let (out, _) = conform(design(&els), &template(), &preset("none", &[key("b")])).unwrap();
        let logo = out.elements.last().unwrap();
        assert_eq!((logo.x, logo.y, logo.w, logo.h), (40, 40, 200, 80));
    }

    #[test]
    fn line_height_follows_template_slot_in_order() {
        let mut slots = [text("body", "1"), text("title", "2"), text("body", "3")];
        for (slot, line_height) in slots.iter_mut().zip([1.1, 1.2, 1.3]) {
            slot["lineHeight"] = line_height.into();
        }
        let els = [text("title", "가"), text("body", "나"), text("body", "다")];
        let (out, _) = conform(design(&els), &design(&slots), &preset("none", &[])).unwrap();
        let got: Vec<f64> = out
            .elements
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Text(t) => Some(t.line_height),
                _ => None,
            })
            .collect();
        assert_eq!(got, [1.2, 1.1, 1.3]);
    }

    #[test]
    fn t5_9_anchored_logo_survives_template_without_logo_slot() {
        let p = preset("br", &[key("b")]);
        let t = design(&[text("title", "제목")]);
        let branded = apply_brand(design(&[text("title", "봄")]), &p);
        let (out, dropped) = conform(branded, &t, &p).unwrap();
        assert_eq!(validate_design(&out, &p), vec![]);
        let logo = out.elements.last().unwrap();
        assert_eq!((out.elements.len(), dropped), (2, 0));
        assert_eq!((logo.x, logo.y, logo.w, logo.h), (810, 1825, 270, 95));
    }

    #[test]
    fn t4_2_saved_design_works_as_template_for_other_size() {
        let saved = [
            text("title", "봄 세일"),
            image("product", Some(key("a"))),
            shape(),
        ];
        let ph = &crate::template::TEST_PLACEHOLDERS;
        let mut t = from_design("a0b1c2d3e4f50617".into(), "봄".into(), design(&saved), ph);
        t.design.canvas.w = 2160;
        let t = fit_to(t.design, 1080, 1920);
        let els = [text("title", "가을"), text("price", "9원")];
        let got = run(&els, &t, &preset("none", &[]));
        assert_eq!(got, Ok((vec!["title:가을".into()], 1)));
    }

    #[test]
    fn t5_8_layout_differs_at_five_percent_of_side() {
        // 1080 의 5% = 54, 1920 의 5% = 96.
        for (field, delta, want) in [
            ("x", 53, false),
            ("x", 54, true),
            ("x", -54, true),
            ("y", 95, false),
            ("y", 96, true),
            ("w", 53, false),
            ("w", 54, true),
            ("h", 95, false),
            ("h", 96, true),
        ] {
            let a = [shape(), text("title", "봄")];
            let mut b = a.clone();
            b[1][field] = (b[1][field].as_i64().unwrap() + delta).into();
            let (a, b) = (design(&a), design(&b));
            assert_eq!(layout_differs(&a, &b), want, "{field} {delta}");
            assert_eq!(layout_differs(&b, &a), want, "{field} {delta}");
        }
    }

    #[test]
    fn t5_8_layout_pairs_by_kind_and_role() {
        let mut far = text("price", "9원");
        far["x"] = 900.into();
        let a = design(&[text("title", "봄"), far.clone()]);
        // 겹침 순서와 문구가 달라도 같은 배치, 짝 없는 요소는 보지 않는다.
        assert!(!layout_differs(&a, &design(&[far, text("title", "여름")])));
        assert!(!layout_differs(&a, &design(&[text("title", "봄")])));
    }
}
