//! 시안(Design) 저장 형식 — design-format.md F2. 범위 검사는 validate(E3)에서 한다.

use serde::{Deserialize, Serialize};

/// 시안 한 장. `elements` 의 배열 순서가 겹침 순서(0 = 맨 아래).
/// 모르는 필드는 읽을 때 무시되고 다시 쓸 때 사라진다 — 같은 v 에서 필드 추가는 F6 규칙.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Design {
    /// 형식 버전(F6). 없으면 역직렬화 실패.
    pub v: u32,
    pub canvas: Canvas,
    pub elements: Vec<Element>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Canvas {
    pub w: u32,
    pub h: u32,
    /// `#RRGGBB`
    pub background: String,
}

/// 요소 공통 필드 + `kind` 태그로 나뉜 종류별 필드.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Element {
    /// 8 hex, 시안 안에서 유일.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// 회전 전 상자의 왼쪽 위, 정수 px.
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    /// 도, 시계 방향, 상자 중심 기준.
    pub rotation: f64,
    #[serde(flatten)]
    pub kind: ElementKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ElementKind {
    Text(TextProps),
    Image(ImageProps),
    Shape(ShapeProps),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Title,
    Subtitle,
    Body,
    Price,
    Required,
    Logo,
    Product,
    Background,
    Deco,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TextProps {
    pub text: String,
    pub font: FontRef,
    /// 글자 크기, 정수 px.
    pub size: u32,
    /// `#RRGGBB`
    pub color: String,
    pub align: Align,
    /// 줄 간격 배수.
    #[serde(default = "default_line_height")]
    pub line_height: f64,
}

pub(crate) fn default_line_height() -> f64 {
    1.25
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FontRef {
    pub family: String,
    pub weight: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ImageProps {
    /// 자산 키(F4). `None` = 빈 자리(템플릿), JSON 에는 `null` 로 쓴다.
    pub src: Option<String>,
    #[serde(default)]
    pub fit: Fit,
    /// AI 에 전할 설명(F7-3). 사용자만 쓰고 출력·템플릿에는 없다. `None` 이면 JSON 에서 생략.
    #[serde(rename = "aiNote", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub ai_note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    #[default]
    Cover,
    Contain,
    Fill,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ShapeProps {
    #[serde(flatten)]
    pub geom: Geom,
    /// `#RRGGBB` 또는 `null`.
    pub fill: Option<String>,
    pub stroke: Option<Stroke>,
}

/// 도형 모양. `geom` 태그.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "geom", rename_all = "lowercase")]
pub enum Geom {
    Rect {
        radius: u32,
    },
    Ellipse,
    /// 상자 세로 중앙의 가로선. 각도는 rotation.
    Line,
    /// SVG path, 요소 상자 기준 0..w×0..h 좌표.
    Path {
        d: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Stroke {
    /// `#RRGGBB`
    pub color: String,
    pub width: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const BASIC: &str = include_str!("../../../../shared/fixtures/design/v1/basic.json");

    fn basic() -> Value {
        serde_json::from_str(BASIC).unwrap()
    }

    #[test]
    fn basic_fixture_round_trips_to_same_json() {
        let original = basic();
        let design: Design = serde_json::from_value(original.clone()).unwrap();
        assert_eq!(serde_json::to_value(&design).unwrap(), original);
    }

    #[test]
    fn basic_fixture_has_every_kind() {
        let design: Design = serde_json::from_value(basic()).unwrap();
        let has = |f: fn(&ElementKind) -> bool| design.elements.iter().any(|e| f(&e.kind));
        assert!(has(|k| matches!(k, ElementKind::Text(_))));
        assert!(has(|k| matches!(k, ElementKind::Image(_))));
        assert!(has(|k| matches!(k, ElementKind::Shape(_))));
    }

    #[test]
    fn unknown_kind_is_rejected() {
        let mut json = basic();
        json["elements"][0]["kind"] = Value::from("video");
        assert!(serde_json::from_value::<Design>(json).is_err());
    }

    #[test]
    fn missing_v_is_rejected() {
        let mut json = basic();
        json.as_object_mut().unwrap().remove("v");
        let err = serde_json::from_value::<Design>(json).unwrap_err();
        assert!(err.to_string().contains("`v`"), "{err}");
    }

    #[test]
    fn image_ai_note_round_trips_beside_src() {
        let mut json = basic();
        json["elements"][0]["aiNote"] = Value::from("빨간 운동화 정면, 흰 배경");
        let design: Design = serde_json::from_value(json.clone()).unwrap();
        let ElementKind::Image(i) = &design.elements[0].kind else {
            panic!("첫 요소는 이미지");
        };
        assert_eq!(i.ai_note.as_deref(), Some("빨간 운동화 정면, 흰 배경"));
        assert_eq!(serde_json::to_value(&design).unwrap(), json);
    }

    #[test]
    fn integer_rotation_is_read() {
        let mut json = basic();
        json["elements"][0]["rotation"] = Value::from(0);
        let design: Design = serde_json::from_value(json).unwrap();
        assert_eq!(design.elements[0].rotation, 0.0);
    }
}
