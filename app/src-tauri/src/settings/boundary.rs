// settings 명령의 외부 경계: 키 저장소 `KeyStore`·상태 확인 `Status` 트레이트와 실제 구현(테스트 대역 자리).
// commands.rs 의 하위 모듈(`#[path]`).
use crate::ai::keys::{self, KeyState};
use crate::ai::{StatusCache, StatusRow};
use crate::error::AppError;

/// 키 저장소 경계. 실제는 `ai::keys`, 테스트는 메모리 대역(ai::keys 테스트와 같은 저장소 target 을 다투지 않게).
pub(super) trait KeyStore {
    fn save(&self, id: &str, key: &str) -> Result<(), AppError>;
    fn last4(&self, id: &str) -> Result<Option<String>, AppError>;
    fn delete(&self, id: &str) -> Result<(), AppError>;
    /// 아래 기본 구현은 잠김이 없는 저장소용(메모리 대역).
    fn status(&self, id: &str) -> Result<KeyState, AppError> {
        let key = self.last4(id)?;
        Ok(key.map_or(KeyState::Missing, |_| KeyState::Readable))
    }
    fn any_locked(&self) -> bool {
        false
    }
    fn unlock(&self) -> Result<(), AppError> {
        Ok(())
    }
}

pub(super) struct OsKeys;

impl KeyStore for OsKeys {
    fn save(&self, id: &str, key: &str) -> Result<(), AppError> {
        keys::save(id, key).map(drop)
    }

    fn last4(&self, id: &str) -> Result<Option<String>, AppError> {
        Ok(keys::load(id)?.map(|k| keys::last4(&k)))
    }

    fn delete(&self, id: &str) -> Result<(), AppError> {
        keys::delete(id)
    }

    fn status(&self, id: &str) -> Result<KeyState, AppError> {
        keys::status(id)
    }

    fn any_locked(&self) -> bool {
        keys::any_locked()
    }

    fn unlock(&self) -> Result<(), AppError> {
        keys::unlock()
    }
}

/// 상태 확인 경계. 실제는 `StatusCache`(CLI 실행), 테스트는 대역(CLI 를 띄우지 않게).
pub(super) trait Status {
    fn snapshot(&self) -> Option<Vec<StatusRow>>;
    fn refresh(&self) -> Vec<StatusRow>;
    /// 캐시와 이미 도는 확인을 쓰지 않는 재확인.
    fn refresh_now(&self) -> Vec<StatusRow>;
}

impl Status for StatusCache {
    fn snapshot(&self) -> Option<Vec<StatusRow>> {
        StatusCache::snapshot(self)
    }

    /// 시작 때 잠금 해제 창이 떠 있으면 닫힐 때까지 기다린 뒤 확인한다(그동안 배지 확인 중).
    fn refresh(&self) -> Vec<StatusRow> {
        keys::start_once();
        StatusCache::refresh(self)
    }

    fn refresh_now(&self) -> Vec<StatusRow> {
        keys::start_once();
        StatusCache::refresh_now(self)
    }
}
