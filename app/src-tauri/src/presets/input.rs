// presets::input: 화면 입력 Value 사전 검사(from_value 전 배열 개수·문자열 바이트 상한)와
// E_TOO_MANY·E_RANGE params, 화면 입력에서 온 문자열의 params·로그용 정리.
use popeditor_core::limits;
use serde_json::Value;

use crate::error::{AppError, ErrorCode};

/// 사전 검사 대상 배열 칸(JSON 경로).
const COUNTED: [&str; 4] = [
    "brand.logos",
    "brand.colors",
    "brand.requiredTexts",
    "outputs",
];
/// shortcut: limits.json 에 outputs 상한이 없어 출력 형식 종류 수(PNG·JPG·PDF·ai)를 코드에 둔다 — limits.json 에 키가 생기면 그것으로.
const OUTPUTS_MAX: usize = 4;
/// 문자열 칸 하나의 바이트 상한(글자 수 검사 전에 거르는 크기 한도).
const MAX_STR_BYTES: usize = 4096;
/// E_TOKEN params 의 토큰 이름 상한(char).
const TOKEN_MAX_CHARS: usize = 20;
/// 로그에 남기는 오류 문구 상한(char).
const LOG_MAX_CHARS: usize = 200;
/// 업로드 파일 이름 상한(char).
const NAME_MAX_CHARS: usize = 255;

/// from_value 전 크기 검사: 배열 개수 상한 초과 = E_TOO_MANY, 문자열 칸(name·fileNamePattern·
/// requiredTexts 각 항목) 4096 바이트 초과 = 글자 수 오류와 같은 E_RANGE. 모양 검사는 하지 않는다.
pub(super) fn check(v: &Value) -> Result<(), AppError> {
    let array = |field: &str| at(v, field).and_then(Value::as_array);
    for field in COUNTED {
        let len = array(field).map_or(0, Vec::len);
        if max_count(field).is_some_and(|max| len > max) {
            return Err(too_many(field));
        }
    }
    let texts = array("brand.requiredTexts").into_iter().flatten();
    let strings = [
        ("name", at(v, "name")),
        ("fileNamePattern", at(v, "fileNamePattern")),
    ]
    .into_iter()
    .chain(texts.map(|t| ("brand.requiredTexts", Some(t))));
    for (field, s) in strings {
        if s.and_then(Value::as_str)
            .is_some_and(|s| s.len() > MAX_STR_BYTES)
        {
            let (min, max) = key_range(field);
            let params = [("field", field), ("min", &min), ("max", &max)];
            return Err(AppError::new(ErrorCode::Range, &params));
        }
    }
    Ok(())
}

/// E_TOO_MANY(params field·n, n = 개수 상한).
pub(super) fn too_many(field: &str) -> AppError {
    let n = max_count(field).map(|n| n.to_string()).unwrap_or_default();
    AppError::new(ErrorCode::TooMany, &[("field", field), ("n", &n)])
}

/// limits 의 (min, max) — 글자 수·수치 칸. 한계가 없는 칸은 빈 값. 안전 여백은 mod 가 변 길이에서 계산한다.
pub(super) fn key_range(field: &str) -> (String, String) {
    fn pair(min: impl ToString, max: impl ToString) -> (String, String) {
        (min.to_string(), max.to_string())
    }
    let l = limits::get();
    match field {
        "name" => pair(l.preset_name_min_chars, l.preset_name_max_chars),
        "w" | "h" => pair(l.preset_size_min_px, l.preset_size_max_px),
        "grid.cols" | "grid.rows" => pair(l.grid_min, l.grid_max),
        "dpi" => pair(l.dpi_min, l.dpi_max),
        "fileNamePattern" => pair(l.file_name_pattern_min_chars, l.file_name_pattern_max_chars),
        "brand.requiredTexts" => pair(l.required_text_min_chars, l.required_text_max_chars),
        _ => Default::default(),
    }
}

/// E_TOKEN params 용 토큰 이름: 숨은 문자 → `?`, 20자까지(fonts 의 이름 정리와 같은 규칙).
pub(super) fn clean_token(name: &str) -> String {
    clean(name, TOKEN_MAX_CHARS)
}

/// 로고 업로드 파일 이름(params·로그용): 숨은 문자 → `?`, 255자까지.
pub(super) fn clean_name(name: &str) -> String {
    clean(name, NAME_MAX_CHARS)
}

fn clean(s: &str, max: usize) -> String {
    s.chars()
        .map(|c| if is_hidden(c) { '?' } else { c })
        .take(max)
        .collect()
}

/// 로그용 오류 문구: 200자까지.
pub(super) fn clip(s: &str) -> String {
    s.chars().take(LOG_MAX_CHARS).collect()
}

/// 배열 칸의 개수 상한(E_TOO_MANY params `n`).
fn max_count(field: &str) -> Option<usize> {
    let l = limits::get();
    match field {
        "outputs" => Some(OUTPUTS_MAX),
        "brand.logos" => Some(l.brand_logos_max),
        "brand.colors" => Some(l.brand_colors_max),
        "brand.requiredTexts" => Some(l.required_texts_max),
        _ => None,
    }
}

/// `a.b` 경로의 값.
fn at<'a>(v: &'a Value, field: &str) -> Option<&'a Value> {
    v.pointer(&format!("/{}", field.replace('.', "/")))
}

/// 제어 문자 또는 포맷·bidi·제로폭 문자(화면에서 보이지 않거나 글 방향을 바꿈).
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

#[cfg(test)]
mod tests {
    use popeditor_core::{Invalid, InvalidKind};
    use serde_json::json;

    use super::*;
    use crate::presets::store::tests::{input, with};
    use crate::presets::{parse, to_app_error};

    fn range(field: &str, min: &str, max: &str) -> AppError {
        let params = [("field", field), ("min", min), ("max", max)];
        AppError::new(ErrorCode::Range, &params)
    }

    #[test]
    fn t3_2_too_many_items_are_rejected_before_shape_parse() {
        let cases = [
            ("/brand/logos", "brand.logos", 5, json!("x")),
            ("/brand/colors", "brand.colors", 12, json!("#000000")),
            (
                "/brand/requiredTexts",
                "brand.requiredTexts",
                5,
                json!("문구"),
            ),
            ("/outputs", "outputs", 4, json!("png")),
        ];
        for (ptr, field, n, item) in cases {
            let at_max = with("개수", ptr, json!(vec![item.clone(); n]));
            check(&at_max).unwrap_or_else(|e| panic!("{field}={n}: {e}"));
            // 항목 모양이 틀려도(-1) 개수 검사가 먼저다.
            let over = with("개수", ptr, json!(vec![json!(-1); n + 1]));
            let n = n.to_string();
            let err = AppError::new(ErrorCode::TooMany, &[("field", field), ("n", &n)]);
            assert_eq!(parse(over).unwrap_err(), err, "{field}");
        }
    }

    #[test]
    fn t3_2_strings_over_4096_bytes_are_e_range_before_shape_parse() {
        let big = "가".repeat(MAX_STR_BYTES / 3 + 1);
        let cases = [
            ("/name", range("name", "1", "40")),
            ("/fileNamePattern", range("fileNamePattern", "1", "100")),
        ];
        for (ptr, err) in cases {
            let mut v = with("x", ptr, json!(big));
            v["w"] = json!(-1);
            assert_eq!(parse(v).unwrap_err(), err, "{ptr}");
        }
        let texts = with("x", "/brand/requiredTexts", json!(["ok", big]));
        let err = range("brand.requiredTexts", "1", "100");
        assert_eq!(parse(texts).unwrap_err(), err);
        let edge = with("x", "/fileNamePattern", json!("a".repeat(MAX_STR_BYTES)));
        assert!(check(&edge).is_ok());
        assert!(check(&input("x")).is_ok() && check(&json!(null)).is_ok());
    }

    #[test]
    fn t3_4_token_param_is_cleaned_and_truncated() {
        let (_, p) = parse(input("x")).unwrap();
        let name = format!("a\u{202E}b\u{200B}\n{}", "z".repeat(40));
        let invalid = Invalid {
            field: "fileNamePattern",
            kind: InvalidKind::Token { name },
        };
        let token = format!("{{a?b??{}}}", "z".repeat(15));
        let err = AppError::new(
            ErrorCode::Token,
            &[("field", "fileNamePattern"), ("token", &token)],
        );
        assert_eq!(to_app_error(&invalid, &p), err);
    }

    #[test]
    fn bad_id_or_shape_is_e_format() {
        let mut bad = input("x");
        bad["id"] = json!("../../meta");
        let err = parse(bad).unwrap_err();
        let id = [("field", "id"), ("example", "0123456789abcdef")];
        assert_eq!(err, AppError::new(ErrorCode::Format, &id));
        let shape = [("field", "preset"), ("example", "Preset")];
        let err = parse(with("x", "/w", json!(-1))).unwrap_err();
        assert_eq!(err, AppError::new(ErrorCode::Format, &shape));
        assert!(err.level() == log::Level::Info && err.cause().is_some());
    }

    #[test]
    fn clip_keeps_200_chars() {
        assert_eq!(clip(&"가".repeat(300)).chars().count(), LOG_MAX_CHARS);
        assert_eq!(clip("짧음"), "짧음");
    }
}
