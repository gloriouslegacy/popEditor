//! 템플릿 저장 형식 — design-format.md F3. 범위 검사는 validate 에서 한다.

use serde::{Deserialize, Serialize};

use crate::migrate::{Format, Step};
use crate::Design;

/// `templates/<id>.json` 한 개. `design.canvas` 는 기준 크기, 텍스트는 자리표시 문구,
/// 이미지는 `src: null`(로고도 자리 + role logo). 템플릿은 자산을 갖지 않는다.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Template {
    /// 형식 버전(F6). 없으면 역직렬화 실패.
    pub v: u32,
    /// 16 hex. 기본 템플릿은 `builtin-*`.
    pub id: String,
    pub name: String,
    pub design: Design,
}

impl Format for Template {
    const STEPS: &'static [Step] = &[];
}

/// 저장 전 정규화(F3): 이름 앞뒤 공백 제거.
pub fn normalize_template(t: &mut Template) {
    t.name = t.name.trim().to_string();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrate::{read, MigrateError};
    use serde_json::Value;

    const BASIC: &str = include_str!("../../../../shared/fixtures/template/v1/basic.json");

    fn basic() -> Value {
        serde_json::from_str(BASIC).unwrap()
    }

    #[test]
    fn basic_fixture_round_trips_as_current_format() {
        let loaded = read::<Template>(basic()).unwrap();
        assert_eq!(loaded.migrated_from, None);
        assert_eq!(serde_json::to_value(&loaded.value).unwrap(), basic());
    }

    #[test]
    fn newer_v_cannot_be_opened() {
        let mut json = basic();
        json["v"] = Value::from(2);
        assert!(matches!(
            read::<Template>(json),
            Err(MigrateError::Newer { v: 2 })
        ));
    }

    #[test]
    fn missing_v_is_bad_version() {
        let mut json = basic();
        json.as_object_mut().unwrap().remove("v");
        assert!(matches!(
            read::<Template>(json),
            Err(MigrateError::BadVersion)
        ));
    }

    #[test]
    fn normalize_trims_name() {
        let mut t: Template = serde_json::from_value(basic()).unwrap();
        t.name = "  봄세일 세로 v2 ".into();
        normalize_template(&mut t);
        assert_eq!(t.name, "봄세일 세로 v2");
    }
}
