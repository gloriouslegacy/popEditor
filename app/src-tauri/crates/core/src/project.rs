//! 프로젝트 메타 저장 형식 — design-format.md F3. 범위 검사는 validate 에서 한다.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::migrate::{Format, Step};
use crate::Preset;

/// `projects/<id>/project.json` — 메타·프리셋 복사본·자산 목록. 시안은 design.json 에 따로.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    /// 형식 버전(F6). 없으면 역직렬화 실패.
    pub v: u32,
    /// 16 hex.
    pub id: String,
    pub name: String,
    /// RFC3339 로컬 오프셋.
    pub created_at: String,
    /// RFC3339 로컬 오프셋.
    pub updated_at: String,
    /// 복사해 온 원래 프리셋 ID(F10 재적용).
    pub preset_source_id: String,
    /// 생성 때의 프리셋 복사본 전체. 원래 프리셋을 고쳐도 바뀌지 않는다.
    pub preset: Preset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    /// 마지막으로 쓴 AI 제공자 ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_provider: Option<String>,
    /// 자산 키(F4) → 원래 파일 정보. 첨부·로고 복사본 모두.
    pub assets: BTreeMap<String, AssetInfo>,
    /// 첨부 순서대로의 자산 키.
    pub attachments: Vec<String>,
}

impl Format for ProjectMeta {
    const STEPS: &'static [Step] = &[];
}

/// 원래 파일 이름·MIME·픽셀 크기(F5 텍스트 대체 전달용).
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AssetInfo {
    pub name: String,
    pub mime: String,
    pub w: u32,
    pub h: u32,
}

/// 저장 전 정규화(F3): 이름 앞뒤 공백 제거.
pub fn normalize_project(p: &mut ProjectMeta) {
    p.name = p.name.trim().to_string();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrate::{read, MigrateError};
    use serde_json::Value;

    const BASIC: &str = include_str!("../../../../shared/fixtures/project/v1/basic.json");
    const MINIMAL: &str = include_str!("../../../../shared/fixtures/project/v1/minimal.json");

    fn json(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn fixtures_round_trip_as_current_format() {
        for src in [BASIC, MINIMAL] {
            let loaded = read::<ProjectMeta>(json(src)).unwrap();
            assert_eq!(loaded.migrated_from, None);
            assert_eq!(serde_json::to_value(&loaded.value).unwrap(), json(src));
        }
    }

    #[test]
    fn missing_optional_fields_read_as_none() {
        let p = read::<ProjectMeta>(json(MINIMAL)).unwrap().value;
        assert_eq!((p.template_id, p.last_provider), (None, None));
    }

    #[test]
    fn newer_v_cannot_be_opened() {
        let mut v = json(BASIC);
        v["v"] = Value::from(2);
        assert!(matches!(
            read::<ProjectMeta>(v),
            Err(MigrateError::Newer { v: 2 })
        ));
    }

    #[test]
    fn missing_v_is_bad_version() {
        let mut v = json(BASIC);
        v.as_object_mut().unwrap().remove("v");
        assert!(matches!(
            read::<ProjectMeta>(v),
            Err(MigrateError::BadVersion)
        ));
    }

    #[test]
    fn normalize_trims_name() {
        let mut p: ProjectMeta = serde_json::from_value(json(BASIC)).unwrap();
        p.name = " 봄 시즌 세일 전단  ".into();
        normalize_project(&mut p);
        assert_eq!(p.name, "봄 시즌 세일 전단");
    }
}
