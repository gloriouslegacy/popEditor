//! 형식 버전 확인·변환 체인 — design-format.md F6. `.v<n>.bak` 보관·로그·오류 코드는 앱(storage) 몫.

use std::fmt;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::Design;

/// v(n) JSON 을 v(n+1) JSON 으로 바꾸는 한 단계. `"v"` 값은 [`read`] 가 올린다.
pub type Step = fn(Value) -> Value;

/// `"v"` 를 가진 저장 파일 타입. `STEPS[i]` = v(i+1) → v(i+2), 현재 v = `STEPS.len() + 1`.
pub trait Format: DeserializeOwned {
    const STEPS: &'static [Step];
}

impl Format for Design {
    const STEPS: &'static [Step] = &[];
}

/// 읽은 값과, 옛 v 에서 변환했다면 그 옛 v(앱이 `<파일>.v<옛 v>.bak` 를 남기는 데 쓴다).
#[derive(Debug)]
pub struct Loaded<T> {
    pub value: T,
    pub migrated_from: Option<u64>,
}

/// 앱 크레이트가 AppError 코드로 매핑할 수 있게 종류만 구분한다.
#[derive(Debug)]
pub enum MigrateError {
    /// 앱이 아는 것보다 큰 v — F10 "열 수 없음".
    Newer { v: u64 },
    /// `"v"` 가 없거나 1 이상의 정수가 아니다.
    BadVersion,
    /// 변환 뒤 타입 역직렬화 실패.
    Invalid(serde_json::Error),
}

impl fmt::Display for MigrateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Newer { v } => write!(f, "newer format v={v}"),
            Self::BadVersion => f.write_str("missing or invalid v"),
            Self::Invalid(e) => write!(f, "invalid content: {e}"),
        }
    }
}

impl std::error::Error for MigrateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Invalid(e) => Some(e),
            _ => None,
        }
    }
}

/// `v` 확인 → 현재 v 까지 변환 → `T` 로 역직렬화.
pub fn read<T: Format>(mut json: Value) -> Result<Loaded<T>, MigrateError> {
    let from = json
        .get("v")
        .and_then(Value::as_u64)
        .filter(|&v| v >= 1)
        .ok_or(MigrateError::BadVersion)?;
    let current = T::STEPS.len() as u64 + 1;
    if from > current {
        return Err(MigrateError::Newer { v: from });
    }
    for (v, step) in (from..current).zip(&T::STEPS[(from - 1) as usize..]) {
        json = step(json);
        json["v"] = Value::from(v + 1);
    }
    let value = serde_json::from_value(json).map_err(MigrateError::Invalid)?;
    let migrated_from = (from < current).then_some(from);
    Ok(Loaded {
        value,
        migrated_from,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    const BASIC: &str = include_str!("../../../../shared/fixtures/design/v1/basic.json");

    fn basic() -> Value {
        serde_json::from_str(BASIC).unwrap()
    }

    #[test]
    fn current_v_reads_without_migration() {
        let loaded = read::<Design>(basic()).unwrap();
        assert_eq!(loaded.value.v, 1);
        assert_eq!(loaded.migrated_from, None);
    }

    #[test]
    fn newer_v_cannot_be_opened() {
        let mut json = basic();
        json["v"] = Value::from(2);
        assert!(matches!(
            read::<Design>(json),
            Err(MigrateError::Newer { v: 2 })
        ));
    }

    #[test]
    fn missing_or_malformed_v_is_bad_version() {
        let mut missing = basic();
        missing.as_object_mut().unwrap().remove("v");
        for json in [
            missing,
            Value::from(1),
            serde_json::json!({ "v": "1" }),
            serde_json::json!({ "v": 0 }),
            serde_json::json!({ "v": 1.5 }),
            serde_json::json!({ "v": -1 }),
        ] {
            assert!(
                matches!(read::<Design>(json.clone()), Err(MigrateError::BadVersion)),
                "{json}"
            );
        }
    }

    #[test]
    fn bad_content_is_invalid() {
        let mut json = basic();
        json["elements"][0]["kind"] = Value::from("video");
        assert!(matches!(
            read::<Design>(json),
            Err(MigrateError::Invalid(_))
        ));
    }

    /// v1 `title` → v2 `name` 로 바뀐 가상의 타입으로 체인을 확인한다.
    #[derive(Debug, Deserialize)]
    struct Renamed {
        v: u32,
        name: String,
    }

    fn rename_title(mut json: Value) -> Value {
        let title = json.as_object_mut().unwrap().remove("title").unwrap();
        json["name"] = title;
        json
    }

    impl Format for Renamed {
        const STEPS: &'static [Step] = &[rename_title];
    }

    #[test]
    fn old_v_runs_chain_and_reports_source_v() {
        let loaded = read::<Renamed>(serde_json::json!({ "v": 1, "title": "a" })).unwrap();
        assert_eq!((loaded.value.v, loaded.value.name.as_str()), (2, "a"));
        assert_eq!(loaded.migrated_from, Some(1));
    }

    #[test]
    fn current_v_skips_chain() {
        let loaded = read::<Renamed>(serde_json::json!({ "v": 2, "name": "b" })).unwrap();
        assert_eq!(loaded.value.name, "b");
        assert_eq!(loaded.migrated_from, None);
    }
}
