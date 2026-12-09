//! AI 대화 수정(F7) 응답 와이어 형식 — design-format.md F5 `{"ops":[…]}`. 추출·크기 상한은 [`crate::ai_wire`] 와 같다.
//! AI 에게 주는 스키마는 `app/shared/ai/edit.schema.json`(손으로 씀) — 필드를 바꾸면 함께 고친다.
//! 값 고치기(clamp·기본색·없는 id 건너뜀)는 적용 단계 몫이고, 여기서는 모양만 본다.

use std::fmt;

use serde::Deserialize;
use serde_json::Value;

use crate::ai_wire::{extract_json, WireElement, WireError};
use crate::limits;

/// 형식 오류. 로그에 그대로 쓰므로 응답 내용은 담지 않는다.
#[derive(Debug, PartialEq)]
pub enum EditWireError {
    /// 1MiB 초과·온전한 JSON 객체 없음([`extract_json`] 오류).
    Extract(WireError),
    /// `ops`·op 필수 필드가 없거나 타입이 틀리다. 모르는 `op` 도 여기다.
    Shape { line: usize, column: usize },
    /// op 수가 `editOpsMax` 를 넘는다.
    TooManyOps,
}

impl EditWireError {
    /// 로그 `ai_wire: stage=<…>` 값(F5 측정).
    pub fn stage(&self) -> &'static str {
        match self {
            Self::Extract(_) => "extract",
            Self::Shape { .. } => "parse",
            Self::TooManyOps => "normalize",
        }
    }
}

impl fmt::Display for EditWireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Extract(e) => e.fmt(f),
            Self::Shape { line, column } => write!(f, "bad shape at {line}:{column}"),
            Self::TooManyOps => f.write_str("too many ops"),
        }
    }
}

impl std::error::Error for EditWireError {}

/// F7 수정 응답. 와이어 타입은 응답 원문을 담아 로그에 찍히지 않게 `Debug` 를 두지 않는다.
#[derive(Deserialize)]
pub struct WireOps {
    pub ops: Vec<WireOp>,
}

/// 스키마는 모든 op 가 같은 키(`op`·`id`·`props`·`element`·`above`, 안 쓰는 것은 null)를 갖고, 안 쓰는 키는 무시한다.
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum WireOp {
    Set(WireSet),
    Add(WireAdd),
    Remove(WireRemove),
}

/// 요소 `id` 의 속성을 바꾼다.
#[derive(Deserialize)]
pub struct WireSet {
    pub id: String,
    pub props: Box<WireProps>,
}

/// 새 요소. 모양은 생성 응답의 요소와 같다. `above` 는 그 위에 놓을 요소 id(null 이면 맨 위).
#[derive(Deserialize)]
pub struct WireAdd {
    pub(crate) element: Box<WireElement>,
    #[serde(default)]
    pub above: Option<String>,
}

#[derive(Deserialize)]
pub struct WireRemove {
    pub id: String,
}

/// 바꿀 속성. null·없음 = 그대로. 모르는 키(`aiNote` 포함 — AI 는 설명을 못 바꾼다, F7-3)는 무시한다.
/// 값은 `Value` 로 받아 적용 단계가 F5 정책 표대로 고친다.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireProps {
    #[serde(default)]
    pub x: Value,
    #[serde(default)]
    pub y: Value,
    #[serde(default)]
    pub w: Value,
    #[serde(default)]
    pub h: Value,
    #[serde(default)]
    pub rotation: Value,
    #[serde(default)]
    pub text: Value,
    #[serde(default)]
    pub size: Value,
    #[serde(default)]
    pub color: Value,
    #[serde(default)]
    pub align: Value,
    #[serde(default)]
    pub line_height: Value,
    #[serde(default)]
    pub fit: Value,
    #[serde(default)]
    pub fill: Value,
    #[serde(default)]
    pub stroke: Value,
    #[serde(default)]
    pub stroke_width: Value,
    #[serde(default)]
    pub radius: Value,
    #[serde(default)]
    pub d: Value,
}

/// 응답 글에서 첫 JSON 객체를 꺼내(코드 울타리·앞뒤 설명 허용) 와이어 타입으로 읽는다.
/// 중첩 깊이는 serde_json 기본 상한(128)이 막는다. ops 0개는 성공(변경 없음)이다.
pub fn parse_ops(text: &str) -> Result<WireOps, EditWireError> {
    let json = extract_json(text).map_err(EditWireError::Extract)?;
    let wire: WireOps = serde_json::from_str(json).map_err(|e| EditWireError::Shape {
        line: e.line(),
        column: e.column(),
    })?;
    if wire.ops.len() > limits::get().edit_ops_max {
        return Err(EditWireError::TooManyOps);
    }
    Ok(wire)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::{Error as _, Visitor};
    use serde_json::json;
    use std::collections::BTreeSet;

    const OPS: &str = include_str!("../../../../shared/fixtures/ai-wire/edit-ops.json");
    const LOOSE: &str = include_str!("../../../../shared/fixtures/ai-wire/edit-loose.json");
    const SCHEMA: &str = include_str!("../../../../shared/ai/edit.schema.json");
    const GENERATE_SCHEMA: &str = include_str!("../../../../shared/ai/generate.schema.json");

    fn stage(text: &str) -> &'static str {
        match parse_ops(text) {
            Ok(_) => "ok",
            Err(e) => e.stage(),
        }
    }

    #[test]
    fn extracts_ops_from_fence_and_noise() {
        let fenced = format!("{{제목}}을 키웠습니다.\n```json\n{OPS}\n```\n{{변경}} 끝");
        assert_eq!(parse_ops(&fenced).unwrap().ops.len(), 4);
        let noisy = format!("수정 결과: {} 끝 {{\"ops\":[]}}", LOOSE.trim());
        assert_eq!(parse_ops(&noisy).unwrap().ops.len(), 3);
    }

    #[test]
    fn set_add_remove_parse() {
        let ops = parse_ops(OPS).unwrap().ops;
        let [WireOp::Set(title), WireOp::Set(price), WireOp::Add(add), WireOp::Remove(rm)] =
            ops.as_slice()
        else {
            panic!("set·set·add·remove 순서가 아니다");
        };
        assert_eq!(title.id, "0a1b2c3d");
        assert_eq!(title.props.size, json!(96));
        assert_eq!(title.props.color, Value::Null);
        assert_eq!(price.props.color, json!("#E60012"));
        assert!(matches!(&*add.element, WireElement::Shape(s) if s.geom == "rect"));
        assert_eq!(add.above.as_deref(), Some("0a1b2c3d"));
        assert_eq!(rm.id, "0a1b2c3f");

        // 스키마를 안 따른 응답: 빠진 키는 null·None, 모르는 키(aiNote 포함)는 무시.
        let ops = parse_ops(LOOSE).unwrap().ops;
        let [WireOp::Set(set), WireOp::Add(add), WireOp::Remove(rm)] = ops.as_slice() else {
            panic!("set·add·remove 순서가 아니다");
        };
        assert_eq!(set.props.size, json!(96));
        assert_eq!(set.props.text, Value::Null);
        assert!(matches!(&*add.element, WireElement::Text(t) if t.text == "9,900원"));
        assert_eq!(add.above, None);
        assert_eq!(rm.id, "0a1b2c3f");
    }

    #[test]
    fn format_errors_are_classified_by_stage() {
        let op = |o: &str| format!(r#"{{"ops":[{o}]}}"#);
        let cases = [
            ("".into(), "extract"),
            ("수정할 수 없습니다".into(), "extract"),
            ("[1,2]".into(), "extract"),
            (r#"{"ops":[{"op":"remove","id":"a"}"#.into(), "extract"),
            ("{}".into(), "parse"),
            (r#"{"ops":{}}"#.into(), "parse"),
            (op(r#"{"id":"a"}"#), "parse"),
            (op(r#"{"op":"move","id":"a"}"#), "parse"),
            (op(r#"{"op":"set","id":"a"}"#), "parse"),
            (op(r#"{"op":"set","id":"a","props":null}"#), "parse"),
            (op(r#"{"op":"set","id":1,"props":{}}"#), "parse"),
            (op(r#"{"op":"remove"}"#), "parse"),
            (op(r#"{"op":"add","element":null}"#), "parse"),
            (op(r#"{"op":"add","element":{"kind":"text"}}"#), "parse"),
            (op(r#"{"op":"add","element":{},"above":"a"}"#), "parse"),
            (
                op(r#"{"op":"add","element":{"kind":"x"},"above":7}"#),
                "parse",
            ),
            (r#"{"ops":[]}"#.into(), "ok"),
            (op(r#"{"op":"set","id":"a","props":{"size":"크게"}}"#), "ok"),
            (op(r#"{"op":"add","element":{"kind":"video"}}"#), "ok"),
        ];
        for (text, want) in cases {
            assert_eq!(stage(&text), want, "{text}");
        }
        let big = format!("{{}}{}", " ".repeat(1024 * 1024));
        assert_eq!(
            parse_ops(&big).err(),
            Some(EditWireError::Extract(WireError::TooLarge))
        );
    }

    #[test]
    fn ops_count_limit_is_edit_ops_max() {
        let remove = r#"{"op":"remove","id":"a"}"#;
        let ops = |n: usize| format!(r#"{{"ops":[{}]}}"#, vec![remove; n].join(","));
        let max = limits::get().edit_ops_max;
        assert_eq!(parse_ops(&ops(max)).unwrap().ops.len(), max);
        let err = parse_ops(&ops(max + 1)).err();
        assert_eq!(err, Some(EditWireError::TooManyOps));
        assert_eq!(err.map(|e| e.stage()), Some("normalize"));
    }

    /// serde 가 구조체를 읽을 때 넘기는 필드 이름(rename 반영)을 받아 적는다 — 구조체 키를 스키마와 견준다.
    struct FieldNames<'a>(&'a mut Vec<&'static str>);

    impl<'de> serde::Deserializer<'de> for FieldNames<'_> {
        type Error = serde::de::value::Error;

        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
            Err(Self::Error::custom("struct only"))
        }

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _: &'static str,
            fields: &'static [&'static str],
            _: V,
        ) -> Result<V::Value, Self::Error> {
            self.0.extend(fields);
            Err(Self::Error::custom("recorded"))
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
            option unit unit_struct newtype_struct seq tuple tuple_struct map enum identifier
            ignored_any
        }
    }

    fn fields<T: for<'de> Deserialize<'de>>() -> BTreeSet<&'static str> {
        let mut names = Vec::new();
        assert!(T::deserialize(FieldNames(&mut names)).is_err());
        names.into_iter().collect()
    }

    fn keys(object: &Value) -> BTreeSet<&str> {
        let map = object.as_object().unwrap();
        map.keys().map(String::as_str).collect()
    }

    /// 생성 스키마와 같은 엄격 꼴(모든 속성 required, 추가 속성 없음) + 키가 와이어 구조체 필드와 같다.
    #[test]
    fn schema_keys_match_wire_structs() {
        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        let op = &schema["properties"]["ops"]["items"];
        let (props, element) = (&op["properties"]["props"], &op["properties"]["element"]);
        for object in [&schema, op, props, element] {
            let required: BTreeSet<_> = object["required"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            assert_eq!(required, keys(&object["properties"]));
            assert_eq!(object["additionalProperties"], json!(false));
        }
        assert_eq!(keys(&schema["properties"]), fields::<WireOps>());
        let mut op_fields = BTreeSet::from(["op"]);
        op_fields.extend(fields::<WireSet>());
        op_fields.extend(fields::<WireAdd>());
        op_fields.extend(fields::<WireRemove>());
        assert_eq!(keys(&op["properties"]), op_fields);
        assert_eq!(keys(&props["properties"]), fields::<WireProps>());
        // 새 요소는 생성 응답의 요소와 같은 꼴(그 키 == 구조체는 ai_wire 테스트가 본다).
        let generate: Value = serde_json::from_str(GENERATE_SCHEMA).unwrap();
        let designs = &generate["properties"]["designs"]["items"];
        let gen_element = &designs["properties"]["elements"]["items"];
        assert_eq!(element["properties"], gen_element["properties"]);
        assert_eq!(element["required"], gen_element["required"]);
        // 엄격 fixture 는 스키마의 키를 빠짐없이 쓴다.
        let wire: Value = serde_json::from_str(OPS).unwrap();
        for o in wire["ops"].as_array().unwrap() {
            assert_eq!(keys(o), keys(&op["properties"]));
            if o["props"].is_object() {
                assert_eq!(keys(&o["props"]), keys(&props["properties"]));
            }
        }
    }

    /// T 가 `Debug` 면 두 impl 이 다 맞아 `A` 를 정하지 못해 컴파일이 깨진다.
    trait AmbiguousIfDebug<A> {}
    impl<T: ?Sized> AmbiguousIfDebug<()> for T {}
    impl<T: ?Sized + fmt::Debug> AmbiguousIfDebug<u8> for T {}
    fn assert_no_debug<T: ?Sized + AmbiguousIfDebug<A>, A>() {}

    #[test]
    fn wire_types_have_no_debug() {
        assert_no_debug::<WireOps, _>();
        assert_no_debug::<WireOp, _>();
        assert_no_debug::<WireSet, _>();
        assert_no_debug::<WireAdd, _>();
        assert_no_debug::<WireRemove, _>();
        assert_no_debug::<WireProps, _>();
    }
}
