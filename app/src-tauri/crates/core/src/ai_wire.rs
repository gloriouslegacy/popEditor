//! AI 응답 와이어 형식 — design-format.md F5. 응답은 외부 입력이라 크기부터 보고, 어떤 입력에도 패닉하지 않는다.
//! AI 에게 주는 스키마는 `app/shared/ai/generate.schema.json`(손으로 씀) — 필드를 바꾸면 함께 고친다.

use std::fmt;

use serde::de::IgnoredAny;
use serde::Deserialize;
use serde_json::Value;

/// 응답 글 상한(바이트). ai `run.rs` 의 CLI 출력 상한과 같다.
const MAX_BYTES: usize = 1024 * 1024;

/// 형식 오류. 로그에 그대로 쓰므로 응답 내용은 담지 않는다.
#[derive(Debug, PartialEq)]
pub enum WireError {
    /// 응답이 1MiB 를 넘는다.
    TooLarge,
    /// 온전한 JSON 객체가 없다(잘린 응답 포함).
    NoJson,
    /// `designs`·`elements`·필수 필드가 없거나 타입이 틀리다. 중첩이 너무 깊은 것도 여기다.
    Shape { line: usize, column: usize },
    /// 시안 하나의 요소 수가 `elementsMax` 를 넘는다.
    TooManyElements,
    /// 정규화하고 남은 요소가 없다.
    NoElements,
}

impl WireError {
    /// 로그 `ai_wire: stage=<…>` 값(F5 측정).
    pub fn stage(&self) -> &'static str {
        match self {
            Self::TooLarge | Self::NoJson => "extract",
            Self::Shape { .. } => "parse",
            Self::TooManyElements | Self::NoElements => "normalize",
        }
    }
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => f.write_str("too large"),
            Self::NoJson => f.write_str("no json object"),
            Self::Shape { line, column } => write!(f, "bad shape at {line}:{column}"),
            Self::TooManyElements => f.write_str("too many elements"),
            Self::NoElements => f.write_str("no usable elements"),
        }
    }
}

impl std::error::Error for WireError {}

/// F5 생성 응답 `{"designs":[…]}`. 와이어 타입은 응답 원문을 담아 로그에 찍히지 않게 `Debug` 를 두지 않는다.
#[derive(Deserialize)]
pub struct WireDesigns {
    pub designs: Vec<WireDesign>,
}

/// 시안 초안 하나. 필수 필드만 타입을 강제하고, 선택 필드는 `Value` 로 받아 [`crate::from_ai`] 가 고친다.
#[derive(Deserialize)]
pub struct WireDesign {
    /// AI 가 따랐다고 답한 템플릿 ID.
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub(crate) background: Value,
    pub(crate) elements: Vec<WireElement>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum WireElement {
    Text(WireText),
    Image(WireImage),
    Shape(WireShape),
    /// 모르는 `kind` — 나머지 필드는 보지 않는다.
    #[serde(other)]
    Unknown,
}

/// 요소 공통 필드.
#[derive(Deserialize)]
pub(crate) struct WireFrame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub role: Value,
    #[serde(default)]
    pub rotation: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireText {
    #[serde(flatten)]
    pub frame: WireFrame,
    pub text: String,
    pub size: f64,
    #[serde(default)]
    pub color: Value,
    #[serde(default)]
    pub align: Value,
    #[serde(default)]
    pub line_height: Value,
}

/// `attachment`·`logo` 는 1부터 세는 번호(첨부 복사본 이름 `a1.png` 와 같은 번호).
#[derive(Deserialize)]
pub(crate) struct WireImage {
    #[serde(flatten)]
    pub frame: WireFrame,
    #[serde(default)]
    pub attachment: Value,
    #[serde(default)]
    pub logo: Value,
    #[serde(default)]
    pub fit: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireShape {
    #[serde(flatten)]
    pub frame: WireFrame,
    pub geom: String,
    #[serde(default)]
    pub fill: Value,
    /// 선 색. null 이면 선 없음.
    #[serde(default)]
    pub stroke: Value,
    #[serde(default)]
    pub stroke_width: Value,
    #[serde(default)]
    pub radius: Value,
    #[serde(default)]
    pub d: Value,
}

/// 응답 글에서 첫 JSON 객체를 찾는다(코드 울타리·앞뒤 설명 허용).
/// `{` 에서 읽다 실패하면 실패한 자리부터 다시 찾는다 — 깨진 JSON 의 안쪽 조각을 다시 읽지 않고, 시간도 길이에 비례한다.
pub fn extract_json(text: &str) -> Result<&str, WireError> {
    if text.len() > MAX_BYTES {
        return Err(WireError::TooLarge);
    }
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        rest = rest.get(start..).unwrap_or_default();
        let mut stream = serde_json::Deserializer::from_str(rest).into_iter::<IgnoredAny>();
        match stream.next() {
            Some(Ok(_)) => return rest.get(..stream.byte_offset()).ok_or(WireError::NoJson),
            Some(Err(e)) => rest = after_failure(rest, &e),
            None => break,
        }
    }
    Err(WireError::NoJson)
}

/// 실패한 글자부터의 나머지. 여는 `{` 는 항상 지난다.
fn after_failure<'a>(text: &'a str, e: &serde_json::Error) -> &'a str {
    let lines = text.split_inclusive('\n').take(e.line().saturating_sub(1));
    let line_start: usize = lines.map(str::len).sum();
    let mut at = (line_start + e.column()).saturating_sub(1).max(1);
    // 열은 바이트 단위라 글자 중간일 수 있다.
    while at < text.len() && !text.is_char_boundary(at) {
        at += 1;
    }
    text.get(at..).unwrap_or_default()
}

/// [`extract_json`] 결과를 와이어 타입으로 읽는다. 중첩 깊이는 serde_json 기본 상한(128)이 막는다.
pub fn parse_wire(json: &str) -> Result<WireDesigns, WireError> {
    serde_json::from_str(json).map_err(|e| WireError::Shape {
        line: e.line(),
        column: e.column(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FENCED: &str = include_str!("../../../../shared/fixtures/ai-wire/fenced.txt");
    const SCHEMA: &str = include_str!("../../../../shared/ai/generate.schema.json");

    fn stage(text: &str) -> &'static str {
        match extract_json(text).and_then(parse_wire) {
            Ok(_) => "ok",
            Err(e) => e.stage(),
        }
    }

    #[test]
    fn extracts_first_object() {
        for (text, want) in [
            (r#"{"a":1}"#, r#"{"a":1}"#),
            ("```json\n{\"a\":1}\n```", r#"{"a":1}"#),
            ("시안입니다:\n{\"a\":\"}{\"}\n끝 {b}", r#"{"a":"}{"}"#),
            ("{제목} 자리 {{\"a\":1}", r#"{"a":1}"#),
            ("{\n\n가나 {\"a\":1}", r#"{"a":1}"#),
            (r#"{"a":1} {"b":2}"#, r#"{"a":1}"#),
        ] {
            assert_eq!(extract_json(text), Ok(want), "{text}");
        }
    }

    #[test]
    fn fenced_fixture_parses() {
        let wire = extract_json(FENCED).and_then(parse_wire).unwrap();
        let ids: Vec<_> = wire.designs.iter().map(|d| d.template.as_deref()).collect();
        assert_eq!(
            ids,
            [Some("builtin-sale-portrait"), Some("builtin-new-portrait")]
        );
    }

    #[test]
    fn format_errors_are_classified_by_stage() {
        let el = |e: &str| format!(r#"{{"designs":[{{"elements":[{e}]}}]}}"#);
        let cases = [
            ("".into(), "extract"),
            ("시안을 만들 수 없습니다".into(), "extract"),
            ("[1,2]".into(), "extract"),
            // 잘린 응답: 안쪽 객체를 집지 않는다.
            (r#"{"designs":[{"elements":[{"a":1}"#.into(), "extract"),
            (
                "```\n{\"designs\":[{\"elements\":[]},\n```".into(),
                "extract",
            ),
            ("{}".into(), "parse"),
            (r#"{"designs":{}}"#.into(), "parse"),
            (r#"{"designs":[{"template":"t"}]}"#.into(), "parse"),
            (el(r#"{"x":0,"y":0,"w":1,"h":1}"#), "parse"),
            (el(r#"{"kind":"image","x":"0","y":0,"w":1,"h":1}"#), "parse"),
            (el(r#"{"kind":"image","y":0,"w":1,"h":1}"#), "parse"),
            (
                el(r#"{"kind":"image","x":1e999,"y":0,"w":1,"h":1}"#),
                "parse",
            ),
            (
                el(r#"{"kind":"text","x":0,"y":0,"w":1,"h":1,"size":9}"#),
                "parse",
            ),
            (el(r#"{"kind":"image","x":0,"y":0,"w":1,"h":1}"#), "ok"),
            (el(r#"{"kind":"video","x":"?"}"#), "ok"),
            (r#"{"designs":[]}"#.into(), "ok"),
        ];
        for (text, want) in cases {
            assert_eq!(stage(&text), want, "{text}");
        }
    }

    #[test]
    fn size_limit_is_one_mib() {
        let pad = |n: usize| format!("{{}}{}", " ".repeat(n - 2));
        assert_eq!(extract_json(&pad(MAX_BYTES)), Ok("{}"));
        assert_eq!(extract_json(&pad(MAX_BYTES + 1)), Err(WireError::TooLarge));
    }

    /// 깊은 중첩·`{` 폭탄은 스택을 넘치게 하거나 오래 걸리지 않고 오류가 된다.
    #[test]
    fn hostile_input_is_rejected() {
        let n = MAX_BYTES / 16;
        let deep = format!(
            r#"{{"designs":[{{"background":{}{},"elements":[]}}]}}"#,
            "[".repeat(n),
            "]".repeat(n)
        );
        assert_eq!(stage(&deep), "parse");
        for unit in ["{", "{\n", r#"{"a":"#, r#"{"a":["#, r#"{"a":1,"#] {
            assert_eq!(stage(&unit.repeat(MAX_BYTES / unit.len())), "extract");
        }
    }

    /// codex `--output-schema` 는 모든 속성이 required 이고 추가 속성이 없어야 받는다(선택 = null 허용) [추정].
    /// 명령줄에는 한 줄로 줄인 것이 나간다 — 2KB 상한은 Windows 명령줄 길이 때문(s4-structure §3).
    #[test]
    fn schema_is_strict_small_and_covers_wire_fields() {
        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        assert!(schema.to_string().len() <= 2048);
        let design = &schema["properties"]["designs"]["items"];
        let element = &design["properties"]["elements"]["items"];
        for object in [&schema, design, element] {
            let props = object["properties"].as_object().unwrap();
            let mut required: Vec<_> = object["required"].as_array().unwrap().iter().collect();
            required.sort_by_key(|v| v.as_str());
            assert!(required
                .iter()
                .map(|v| v.as_str().unwrap())
                .eq(props.keys()));
            assert_eq!(object["additionalProperties"], json!(false));
        }
        let wire: Value = serde_json::from_str(extract_json(FENCED).unwrap()).unwrap();
        for e in wire["designs"][0]["elements"].as_array().unwrap() {
            assert!(e
                .as_object()
                .unwrap()
                .keys()
                .eq(element["properties"].as_object().unwrap().keys()));
        }
    }
}
