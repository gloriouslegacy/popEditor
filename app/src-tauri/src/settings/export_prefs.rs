// settings::export_prefs: 파일 최상위 `export.lastDir` — 마지막 출력 폴더(spec F9, nav-drafts/s6-structure.md §2-3).
// 값만 다룬다: 폴더가 지금 있는지·기본 폴더로 되돌리기는 부르는 export 몫. 경로에 사용자 이름이 들어 있어 로그에 남기지 않는다.
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::{store, SettingsStore};
use crate::error::AppError;
use crate::platform;

/// 외부 입력 사전 검사 상한: 경로 바이트(Unix PATH_MAX).
const MAX_DIR_BYTES: usize = 4096;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportPrefs {
    last_dir: Option<String>,
}

impl SettingsStore {
    /// 저장된 마지막 출력 폴더(절대 경로). 없으면 None.
    pub(crate) fn get_last_dir(&self) -> Option<PathBuf> {
        self.lock().export.last_dir.as_ref().map(PathBuf::from)
    }

    /// 절대 경로·UTF-8·상한 안만 저장한다. 그 밖·쓰기 실패 = E_SAVE, 메모리는 이전 값.
    pub(crate) fn set_last_dir(&self, path: &Path) -> Result<(), AppError> {
        let Some(dir) = path.to_str().filter(|s| valid(s)) else {
            let cause = format!("last dir not storable bytes={}", path.as_os_str().len());
            return Err(store::save_error().with_cause(cause));
        };
        self.update(|p| p.export.last_dir = Some(dir.to_owned()))
    }
}

/// 빈 값은 절대 경로가 아니라 여기서 걸린다. 네트워크·장치 경로도 거부(`platform::is_local_absolute`).
fn valid(dir: &str) -> bool {
    dir.len() <= MAX_DIR_BYTES && platform::is_local_absolute(Path::new(dir))
}

/// 파일의 `export` 값. 칸 없음 → 없음. 모양이 다르거나 절대 경로·상한 안이 아니면 없음 + WARN 한 줄(값은 남기지 않음).
pub(super) fn from_value(export: &Value) -> ExportPrefs {
    let raw = &export["lastDir"];
    let last_dir = raw.as_str().filter(|s| valid(s)).map(str::to_owned);
    if last_dir.is_none() && !(raw.is_null() && (export.is_null() || export.is_object())) {
        log::warn!(target: "settings", "settings export lastDir ignored, default folder used");
    }
    ExportPrefs { last_dir }
}

#[cfg(test)]
#[path = "export_prefs_tests.rs"]
mod tests;
