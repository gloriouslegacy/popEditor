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
pub(crate) const TEXT_COLOR: &str = "#000000";
pub(crate) const SHAPE_COLOR: &str = "#CCCCCC";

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
    let mut n = Normalizer::new(preset, attachments);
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

/// 와이어 값 → 시안 값 변환과 고친 개수. F7 수정(apply_ops)도 같은 규칙으로 쓴다.
pub(crate) struct Normalizer<'a> {
    preset: &'a Preset,
    attachments: &'a [String],
    pub(crate) fixes: AiFixes,
}

impl<'a> Normalizer<'a> {
    pub(crate) fn new(preset: &'a Preset, attachments: &'a [String]) -> Self {
        Self {
            preset,
            attachments,
            fixes: AiFixes::default(),
        }
    }

    /// None = 버릴 요소.
    pub(crate) fn element(&mut self, wire: &WireElement, id: String) -> Option<Element> {
        let (frame, kind) = match wire {
            WireElement::Text(t) => (&t.frame, ElementKind::Text(self.text(t))),
            WireElement::Image(i) => (&i.frame, ElementKind::Image(self.image(i)?)),
            WireElement::Shape(s) => (&s.frame, ElementKind::Shape(self.shape(s)?)),
            WireElement::Unknown => return None,
        };
        let WireFrame { x, y, w, h, .. } = *frame;
        Some(Element {
            id,
            role: known(&frame.role),
            x: self.position(x),
            y: self.position(y),
            w: self.length(w),
            h: self.length(h),
            rotation: rotation(frame.rotation.as_f64().unwrap_or(0.0)),
            kind,
        })
    }

    fn text(&mut self, t: &WireText) -> TextProps {
        // 없거나 숫자가 아니면 기본값.
        let line_height = t.line_height.as_f64().unwrap_or_else(default_line_height);
        let font = &self.preset.brand.body_font;
        TextProps {
            text: self.text_chars(&t.text),
            font: FontRef {
                family: font.family.clone(),
                weight: font.weight,
            },
            size: self.text_size(t.size),
            color: self.color(&t.color, TEXT_COLOR),
            align: known(&t.align).unwrap_or(Align::Left),
            line_height: self.line_height(line_height),
        }
    }

    /// `textMaxChars` 글자까지 자른다.
    pub(crate) fn text_chars(&mut self, s: &str) -> String {
        let text: String = s.chars().take(design_limits().text_max_chars).collect();
        self.fixes.truncated += usize::from(text.len() < s.len());
        text
    }

    pub(crate) fn text_size(&mut self, v: f64) -> u32 {
        let l = design_limits();
        self.clamp(v, l.text_size_min_px.into(), l.text_size_max_px.into()) as u32
    }

    /// 배수라 반올림하지 않고 범위로만 고친다.
    pub(crate) fn line_height(&mut self, v: f64) -> f64 {
        let l = design_limits();
        let (min, max) = (l.line_height_min, l.line_height_max);
        self.fixes.clamped += usize::from(!(min..=max).contains(&v));
        v.clamp(min, max)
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
        let geom = match s.geom.as_str() {
            "rect" => Geom::Rect {
                radius: self.radius(s.radius.as_f64().unwrap_or(0.0)),
            },
            "ellipse" => Geom::Ellipse,
            "line" => Geom::Line,
            "path" => Geom::Path { d: path_d(&s.d)? },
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

    /// 요소 위치 범위의 px 좌표.
    pub(crate) fn position(&mut self, v: f64) -> i32 {
        let l = design_limits();
        let (min, max) = (l.element_pos_min_px, l.element_pos_max_px);
        self.clamp(v, min.into(), max.into()) as i32
    }

    /// 사각형 모서리 반지름: 0 ~ 요소 크기 상한.
    pub(crate) fn radius(&mut self, v: f64) -> u32 {
        self.clamp(v, 0.0, design_limits().element_size_max_px.into()) as u32
    }

    /// 요소 크기 범위의 px 길이. 선 굵기도 같은 범위를 쓴다.
    pub(crate) fn length(&mut self, v: f64) -> u32 {
        let l = design_limits();
        let (min, max) = (l.element_size_min_px, l.element_size_max_px);
        self.clamp(v, min.into(), max.into()) as u32
    }

    /// `#RRGGBB` 대문자. 형식이 틀리거나 없으면 기본색.
    pub(crate) fn color(&mut self, v: &Value, default: &str) -> String {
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
pub(crate) fn known<'a, T: Deserialize<'a>>(v: &'a Value) -> Option<T> {
    T::deserialize(v).ok()
}

/// path `d` 문자열이 길이(`pathDMaxChars`)·허용 글자 안이면 그 값, 아니면 None.
pub(crate) fn path_d(v: &Value) -> Option<String> {
    let max = design_limits().path_d_max_chars;
    let d = v.as_str()?;
    (d.chars().count() <= max && is_path_charset(d)).then(|| d.to_string())
}

/// F2 회전: [0, 360), 소수 2자리.
pub(crate) fn rotation(deg: f64) -> f64 {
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
#[path = "from_ai_tests.rs"]
mod tests;
