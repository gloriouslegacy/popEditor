// settings: 앱 설정 파일 `settings.json`(spec F2 AI 우선순위·인증 방식)과 상태 `SettingsStore`.
// 파일 읽기·쓰기·정규화는 store.rs. 키 원문·끝 4자리는 여기 타입에 칸이 없다(파일에 저장하지 않음).
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "F2 settings 명령 발주에서 사용")
)]
mod store;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorCode};

/// 외부 입력 사전 검사 상한: 우선순위 길이.
const MAX_ORDER_LEN: usize = 16;

/// 제공자별 인증 방식. 파일 값 `"account"` | `"apiKey"`, 기본 계정 로그인.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AuthMode {
    #[default]
    Account,
    ApiKey,
}

/// 파일의 `ai` 칸. 정규화 뒤에는 order 가 알려진 id 전부(기본 순서로 채움), auth 가 알려진 id 마다 한 값.
/// 칸이 빠진 파일은 손상이 아니라 빈 값으로 읽고 정규화가 채운다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Prefs {
    #[serde(default)]
    pub(crate) order: Vec<String>,
    #[serde(default)]
    pub(crate) auth: BTreeMap<String, AuthMode>,
}

/// 설정 상태(boot 가 데이터 폴더로 만들어 manage). 메모리 사본 + 디스크, 쓰기는 락 안에서 직렬화.
pub(crate) struct SettingsStore {
    dir: PathBuf,
    prefs: Mutex<Prefs>,
    /// false = 읽을 수 없는(더 새 형식·읽기 실패·백업 실패) 파일을 덮어쓰지 않도록 저장 거부(E_SAVE).
    writable: bool,
}

impl SettingsStore {
    /// `<dir>/settings.json` 을 읽는다. 없으면 기본값(저장하지 않음), 손상이면 `.corrupt` 백업 후 기본값.
    pub(crate) fn load(dir: &Path) -> Self {
        let (prefs, writable) = store::read(dir);
        Self {
            dir: dir.to_owned(),
            prefs: Mutex::new(prefs),
            writable,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Prefs> {
        self.prefs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn get(&self) -> Prefs {
        self.lock().clone()
    }

    /// 길이 16 초과·모르는 id = E_FORMAT(쓰지 않음). 중복·빠진 id 는 정규화가 정리한다.
    pub(crate) fn set_order(&self, order: Vec<String>) -> Result<(), AppError> {
        if order.len() > MAX_ORDER_LEN {
            return Err(format_error("order", r#"["claude","codex","agy"]"#));
        }
        order.iter().try_for_each(|id| check_id(id))?;
        self.update(|p| p.order = order)
    }

    /// 모르는 id = E_FORMAT(쓰지 않음).
    pub(crate) fn set_auth(&self, id: &str, mode: AuthMode) -> Result<(), AppError> {
        check_id(id)?;
        self.update(|p| {
            p.auth.insert(id.to_owned(), mode);
        })
    }

    /// 락 안: 사본 변경 → 정규화 → (같으면 끝) → 원자적 쓰기 → 성공 시에만 메모리 반영(실패면 이전 값 유지, E_SAVE).
    fn update(&self, change: impl FnOnce(&mut Prefs)) -> Result<(), AppError> {
        // 쓰기를 락 안에 두는 이유: 쓰기가 성공해야 메모리에 반영하고, 동시 쓰기를 순서대로 직렬화한다(작은 파일).
        let mut prefs = self.lock();
        let mut next = prefs.clone();
        change(&mut next);
        let next = store::normalize(next);
        if next == *prefs {
            return Ok(());
        }
        if !self.writable {
            log::warn!(target: "settings", "settings save refused, unreadable file kept path={}", store::FILE);
            return Err(store::save_error());
        }
        store::write(&self.dir, &next)?;
        log::info!(target: "settings", "settings saved order={:?} auth={:?}", next.order, next.auth);
        *prefs = next;
        Ok(())
    }
}

fn check_id(id: &str) -> Result<(), AppError> {
    if !store::is_known(id) {
        return Err(format_error("id", "claude"));
    }
    Ok(())
}

fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}
