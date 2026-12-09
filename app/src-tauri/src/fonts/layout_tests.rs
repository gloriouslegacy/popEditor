// fonts_layout 테스트(layout.rs 의 `mod tests`): 줄바꿈 골든(app/shared/fixtures/layout)과 같은 결과(T9.8 기반),
// 개수·글자 수·크기·폭 상한 거부, 업로드 폰트 사용.
use popeditor_render::Align;
use serde_json::{json, Value};

use super::*;
use crate::fonts::check::tests::renamed;
use crate::fonts::store::tests::TempDir;

fn empty_store() -> FontStore {
    FontStore::new(&std::env::temp_dir().join("popeditor-fonts-none"))
}

fn text(content: &str) -> TextInput {
    TextInput {
        content: content.to_owned(),
        family: "Pretendard".to_owned(),
        weight: 400,
        size: 24.0,
        line_height: 1.2,
        width: 300.0,
        align: Align::Left,
    }
}

/// 정수가 아닌 수를 0.01 로 반올림(render 골든 테스트와 같은 비교).
fn rounded(v: Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.into_iter().map(rounded).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, rounded(v))).collect()),
        Value::Number(n) if !n.is_u64() && !n.is_i64() => {
            json!((n.as_f64().expect("f64") * 100.0).round() / 100.0)
        }
        other => other,
    }
}

fn range(field: &str, min: &str, max: &str) -> AppError {
    AppError::new(
        ErrorCode::Range,
        &[("field", field), ("min", min), ("max", max)],
    )
}

/// T9.8 기반: 골든 입력 전부를 한 묶음으로 보내면 요소마다 골든과 같은 줄·런·기준선이 같은 순서로 온다.
#[test]
fn t9_8_batch_matches_layout_golden_fixtures() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared/fixtures/layout");
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .expect("fixtures/layout")
        .map(|e| e.expect("entry").path())
        .collect();
    paths.sort();
    let fixtures: Vec<Value> = paths
        .iter()
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).expect("read")).expect("json"))
        .collect();
    assert_eq!(fixtures.len(), 11);
    let inputs: Vec<TextInput> = fixtures
        .iter()
        .map(|f| serde_json::from_value(f["input"].clone()).expect("input"))
        .collect();
    let layouts = layout_all(&empty_store(), &inputs).expect("layout");
    assert_eq!(layouts.len(), fixtures.len());
    for ((path, fixture), l) in paths.iter().zip(&fixtures).zip(layouts) {
        let actual = rounded(serde_json::to_value(l).expect("json"));
        assert_eq!(actual, rounded(fixture["layout"].clone()), "{path:?}");
    }
}

#[test]
fn count_over_elements_max_is_e_too_many() {
    let max = popeditor_core::limits::get().elements_max;
    let mut texts = vec![text("가"); max];
    assert_eq!(layout_all(&empty_store(), &texts).map(|l| l.len()), Ok(max));
    texts.push(text("가"));
    let n = max.to_string();
    let err = AppError::new(ErrorCode::TooMany, &[("field", "texts"), ("n", &n)]);
    assert_eq!(layout_all(&empty_store(), &texts), Err(err));
}

#[test]
fn content_over_text_max_chars_is_e_range() {
    let max = popeditor_core::limits::get().text_max_chars;
    let ok = text(&"가".repeat(max));
    assert!(layout_all(&empty_store(), &[ok]).is_ok());
    let long = text(&"가".repeat(max + 1));
    let err = range("content", "0", &max.to_string());
    assert_eq!(layout_all(&empty_store(), &[text("가"), long]), Err(err));
}

#[test]
fn size_and_width_outside_limits_are_e_range() {
    let store = empty_store();
    let size = |v: f32| TextInput {
        size: v,
        ..text("가")
    };
    let width = |v: f32| TextInput {
        width: v,
        ..text("가")
    };
    for ok in [size(1.0), size(2000.0), width(1.0), width(32768.0)] {
        assert!(layout_all(&store, &[ok]).is_ok());
    }
    for bad in [size(0.0), size(2001.0), size(f32::NAN)] {
        assert_eq!(layout_all(&store, &[bad]), Err(range("size", "1", "2000")));
    }
    for bad in [width(0.0), width(32769.0), width(f32::INFINITY)] {
        assert_eq!(
            layout_all(&store, &[bad]),
            Err(range("width", "1", "32768"))
        );
    }
}

#[test]
fn bad_line_height_is_e_format_with_cause() {
    let bad = TextInput {
        line_height: 0.0,
        ..text("가")
    };
    let err = layout_all(&empty_store(), &[bad]).expect_err("rejected");
    let params = [("field", "lineHeight"), ("example", "1.25")];
    assert_eq!(err, AppError::new(ErrorCode::Format, &params));
    assert_eq!(err.cause(), Some("layout err=layout input out of range"));
}

/// 업로드 패밀리는 그 패밀리의 가장 가까운 굵기로 그리고 대체가 아니다. 없는 패밀리는 Pretendard 대체.
#[test]
fn upload_family_is_used_and_missing_family_falls_back() {
    let tmp = TempDir::new("layout");
    let store = FontStore::new(&tmp.0);
    let font = renamed("Pretendard-Bold.otf", "Pretendard", "BrandSans1");
    store.upload("b.otf", &font, false).expect("upload");
    let brand = TextInput {
        family: "BrandSans1".to_owned(),
        ..text("봄 세일")
    };
    let missing = TextInput {
        family: "NoSuchFont".to_owned(),
        ..text("봄 세일")
    };
    let layouts = layout_all(&store, &[brand, missing]).expect("layout");
    let font = &layouts[0].lines[0].runs[0].font;
    assert_eq!((font.family.as_str(), font.weight), ("BrandSans1", 700));
    assert!(!layouts[0].fallback);
    let font = &layouts[1].lines[0].runs[0].font;
    assert_eq!((font.family.as_str(), font.weight), ("Pretendard", 400));
    assert!(layouts[1].fallback);
}
