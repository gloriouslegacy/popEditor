//! AI 와이어 → 시안 정규화 — design-format.md F5 검증 정책 표. 순수 함수, 수치 한계는 `app/shared/limits.json` 에서만.
//! 브랜드 폰트·로고 고정 위치·템플릿 구성은 다음 단계(brand·conform) 몫이다.

use serde::Deserialize;
use serde_json::Value;

use crate::ai_wire::{
    WireDesign, WireElement, WireError, WireFrame, WireImage, WireShape, WireText,
};
use crate::design::default_line_height;
use crate::validate::is_hex_color;
use crate::validate_design::{design_limits, is_path_charset};
use crate::{
    Align, Canvas, Design, Element, ElementKind, FontRef, Geom, ImageProps, Preset, ShapeProps,
    Stroke, TextProps,
};

const BACKGROUND: &str = "#FFFFFF";
const TEXT_COLOR: &str = "#000000";
const SHAPE_COLOR: &str = "#CCCCCC";

/// 고쳐 받은 개수. 호출부(jobs)가 로그 한 줄로 남긴다.
#[derive(Debug, Default, PartialEq)]
pub struct AiFixes {
    /// 버린 요소(모르는 kind·geom, 없는 첨부·로고 번호, path `d` 없음·길이 초과·허용 밖 글자).
    pub dropped: usize,
    /// limits 범위로 고친 수치.
    pub clamped: usize,
    /// 기본색으로 바꾼 색.
    pub recolored: usize,
    /// 잘라낸 텍스트.
    pub truncated: usize,
}

/// 초안 하나를 프리셋 크기의 시안으로 바꾼다. `attachments` 는 첨부 자산 키(번호 순),
/// `id_seed` 는 호출부가 만든 난수 — 요소 ID 는 여기서부터 하나씩 늘려 시안 안에서 겹치지 않는다.
/// 글꼴은 모두 본문 폰트로 둔다(제목 폰트는 brand 몫).
pub fn from_ai(
    draft: &WireDesign,
    preset: &Preset,
    attachments: &[String],
    id_seed: u32,
) -> Result<(Design, AiFixes), WireError> {
    if draft.elements.len() > design_limits().elements_max {
        return Err(WireError::TooManyElements);
    }
    let mut n = Normalizer {
        preset,
        attachments,
        fixes: AiFixes::default(),
    };
    let background = n.color(&draft.background, BACKGROUND);
    let mut elements = Vec::new();
    let mut id = id_seed;
    for wire in &draft.elements {
        match n.element(wire, format!("{id:08x}")) {
            Some(e) => elements.push(e),
            None => n.fixes.dropped += 1,
        }
        id = id.wrapping_add(1);
    }
    if elements.is_empty() {
        return Err(WireError::NoElements);
    }
    let canvas = Canvas {
        w: preset.w,
        h: preset.h,
        background,
    };
    let design = Design {
        v: 1,
        canvas,
        elements,
    };
    Ok((design, n.fixes))
}

struct Normalizer<'a> {
    preset: &'a Preset,
    attachments: &'a [String],
    fixes: AiFixes,
}

impl Normalizer<'_> {
    /// None = 버릴 요소.
    fn element(&mut self, wire: &WireElement, id: String) -> Option<Element> {
        let (frame, kind) = match wire {
            WireElement::Text(t) => (&t.frame, ElementKind::Text(self.text(t))),
            WireElement::Image(i) => (&i.frame, ElementKind::Image(self.image(i)?)),
            WireElement::Shape(s) => (&s.frame, ElementKind::Shape(self.shape(s)?)),
            WireElement::Unknown => return None,
        };
        let WireFrame { x, y, w, h, .. } = *frame;
        let l = design_limits();
        let (pos_min, pos_max) = (l.element_pos_min_px, l.element_pos_max_px);
        Some(Element {
            id,
            role: known(&frame.role),
            x: self.clamp(x, pos_min.into(), pos_max.into()) as i32,
            y: self.clamp(y, pos_min.into(), pos_max.into()) as i32,
            w: self.length(w),
            h: self.length(h),
            rotation: rotation(frame.rotation.as_f64().unwrap_or(0.0)),
            kind,
        })
    }

    fn text(&mut self, t: &WireText) -> TextProps {
        let l = design_limits();
        let text: String = t.text.chars().take(l.text_max_chars).collect();
        self.fixes.truncated += usize::from(text.len() < t.text.len());
        // 배수라 반올림하지 않는다. 없거나 숫자가 아니면 기본값.
        let line_height = t.line_height.as_f64().unwrap_or_else(default_line_height);
        let (lh_min, lh_max) = (l.line_height_min, l.line_height_max);
        self.fixes.clamped += usize::from(!(lh_min..=lh_max).contains(&line_height));
        let font = &self.preset.brand.body_font;
        TextProps {
            text,
            font: FontRef {
                family: font.family.clone(),
                weight: font.weight,
            },
            size: self.clamp(t.size, l.text_size_min_px.into(), l.text_size_max_px.into()) as u32,
            color: self.color(&t.color, TEXT_COLOR),
            align: known(&t.align).unwrap_or(Align::Left),
            line_height: line_height.clamp(lh_min, lh_max),
        }
    }

    /// 첨부·로고 번호(1부터)를 자산 키로 바꾼다. 번호가 없거나 범위 밖이면 None.
    fn image(&self, i: &WireImage) -> Option<ImageProps> {
        let (keys, number) = if i.attachment.is_null() {
            (self.preset.brand.logos.as_slice(), &i.logo)
        } else {
            (self.attachments, &i.attachment)
        };
        let index = usize::try_from(number.as_u64()?).ok()?.checked_sub(1)?;
        Some(ImageProps {
            src: Some(keys.get(index)?.clone()),
            fit: known(&i.fit).unwrap_or_default(),
            ai_note: None,
        })
    }

    fn shape(&mut self, s: &WireShape) -> Option<ShapeProps> {
        let l = design_limits();
        let geom = match s.geom.as_str() {
            "rect" => Geom::Rect {
                radius: self.clamp(
                    s.radius.as_f64().unwrap_or(0.0),
                    0.0,
                    l.element_size_max_px.into(),
                ) as u32,
            },
            "ellipse" => Geom::Ellipse,
            "line" => Geom::Line,
            "path" => Geom::Path {
                d: s.d
                    .as_str()
                    .filter(|d| d.chars().count() <= l.path_d_max_chars && is_path_charset(d))?
                    .to_string(),
            },
            _ => return None,
        };
        let fill = (!s.fill.is_null()).then(|| self.color(&s.fill, SHAPE_COLOR));
        let stroke = (!s.stroke.is_null()).then(|| Stroke {
            color: self.color(&s.stroke, SHAPE_COLOR),
            width: self.length(s.stroke_width.as_f64().unwrap_or(1.0)),
        });
        Some(ShapeProps { geom, fill, stroke })
    }

    /// 반올림한 뒤 범위로 고친다. JSON 숫자라 NaN 은 없다.
    fn clamp(&mut self, v: f64, min: f64, max: f64) -> f64 {
        let v = v.round();
        self.fixes.clamped += usize::from(v < min || v > max);
        v.clamp(min, max)
    }

    /// 요소 크기 범위의 px 길이. 선 굵기도 같은 범위를 쓴다.
    fn length(&mut self, v: f64) -> u32 {
        let l = design_limits();
        let (min, max) = (l.element_size_min_px, l.element_size_max_px);
        self.clamp(v, min.into(), max.into()) as u32
    }

    /// `#RRGGBB` 대문자. 형식이 틀리거나 없으면 기본색.
    fn color(&mut self, v: &Value, default: &str) -> String {
        match v.as_str().filter(|c| is_hex_color(c)) {
            Some(c) => c.to_ascii_uppercase(),
            None => {
                self.fixes.recolored += 1;
                default.to_string()
            }
        }
    }
}

/// 아는 enum 값이면 그 값, null·모르는 값이면 None.
fn known<'a, T: Deserialize<'a>>(v: &'a Value) -> Option<T> {
    T::deserialize(v).ok()
}

/// F2 회전: [0, 360), 소수 2자리.
fn rotation(deg: f64) -> f64 {
    let full = design_limits().element_rotation_max_deg;
    let r = (deg.rem_euclid(full) * 100.0).round() / 100.0;
    // 반올림이 360 을 만들 수 있다. + 0.0 은 -0 을 0 으로 바꾼다.
    if r < full {
        r + 0.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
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
        let draft =
            serde_json::from_value(json!({ "background": "#FFFFFF", "elements": elements }));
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
}
