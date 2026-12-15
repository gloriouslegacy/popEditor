// presets::store: `presets/<id>.json` 읽기·쓰기·목록·삭제와 이름 중복 검사, 저장·복제·삭제 흐름(명세 F3).
// 파일 쓰기는 storage::write_atomic 만 거친다. 저장·복제·삭제는 `lock()` 안에서 직렬화한다.
// core 검증 결과 → E_ 코드 매핑은 mod.rs(`to_app_error`)를 부른다.

use std::cmp::Ordering;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use popeditor_core::{
    copy_name, migrate, normalize_preset, validate_preset, validate_preset_name_unique, Invalid,
    Preset,
};

use super::{id6, load, to_app_error, warnings, PresetSummary, Saved};
use crate::error::{text_in, AppError, ErrorCode, Lang};
use crate::storage::{self, id};

pub(super) const DIR: &str = "presets";
const ID_HEX_LEN: usize = 16;
/// 이보다 큰 `<id>.json` 은 읽지 않고 손상 취급.
const MAX_FILE_BYTES: u64 = 1 << 20;

/// 프리셋 저장소(boot 가 데이터 폴더로 만들어 manage). 메모리 사본 없이 매번 파일을 읽는다.
pub(crate) struct PresetStore {
    pub(super) dir: PathBuf,
    lock: Mutex<()>,
}

impl PresetStore {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join(DIR),
            lock: Mutex::new(()),
        }
    }

    /// 저장·중복 검사·삭제를 한 줄로 세운다(읽기만 하는 목록·조회는 잡지 않음 — 쓰기는 rename 으로 원자적).
    pub(super) fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `id` 는 [`is_valid_id`] 를 통과한 값.
    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn exists(&self, id: &str) -> bool {
        self.path(id).is_file()
    }

    /// 없으면 None. 읽기·형식 실패 = E_FILE_BROKEN(자기 파일 손상 → fault, 사유는 원인으로).
    pub(super) fn read(&self, id: &str) -> Result<Option<Preset>, AppError> {
        read_file(&self.path(id), id).map_err(|err| {
            let e = AppError::new(ErrorCode::FileBroken, &[("file", &rel(id))]);
            e.with_cause(err).fault()
        })
    }

    /// 읽을 수 있는 프리셋 전부(순서 없음). 손상 파일은 빼고 WARN 한 줄. 폴더가 없으면 빈 목록.
    pub(super) fn all(&self) -> Result<Vec<Preset>, AppError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                let err = AppError::new(ErrorCode::FileBroken, &[("file", DIR)]);
                let cause = format!("dir kind={:?} {e}", e.kind());
                return Err(err.with_cause(cause).fault());
            }
        };
        let (mut out, mut skipped) = (Vec::new(), Vec::new());
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    skipped.push(format!("entry: {e}"));
                    continue;
                }
            };
            let name = entry.file_name();
            let id = name.to_str().and_then(|n| n.strip_suffix(".json"));
            let Some(id) = id.filter(|id| is_valid_id(id)) else {
                continue;
            };
            match read_file(&entry.path(), id) {
                Ok(Some(p)) => out.push(p),
                Ok(None) => {}
                Err(err) => skipped.push(format!("{id}.json: {err}")),
            }
        }
        if !skipped.is_empty() {
            log::warn!(target: "presets", "corrupt presets skipped dir={DIR} count={} files={skipped:?}", skipped.len());
        }
        Ok(out)
    }

    /// `<id>.json` 을 원자적으로 쓴다. 실패 = E_SAVE(원본은 그대로).
    fn write(&self, p: &Preset) -> Result<(), AppError> {
        let bytes = serde_json::to_vec_pretty(p).expect("Preset always serializes to JSON");
        fs::create_dir_all(&self.dir)
            .and_then(|()| storage::write_atomic(&self.path(&p.id), &bytes))
            .map_err(|e| {
                let err = AppError::new(ErrorCode::Save, &[("path", &rel(&p.id))]);
                err.with_cause(format!("write kind={:?} {e}", e.kind()))
            })
    }

    /// 지웠으면 true, 없었으면 false. 그 밖 실패 = E_SAVE.
    fn remove(&self, id: &str) -> Result<bool, AppError> {
        match fs::remove_file(self.path(id)) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => {
                let err = AppError::new(ErrorCode::Save, &[("path", &rel(id))]);
                Err(err.with_cause(format!("remove kind={:?} {e}", e.kind())))
            }
        }
    }
}

/// 화면에 보낼 수 있는 데이터 폴더 기준 상대 이름(절대 경로는 로그에도 오류에도 넣지 않음).
fn rel(id: &str) -> String {
    format!("{DIR}/{id}.json")
}

/// 없으면 Ok(None). JSON·형식 버전·타입 오류, 내용 id 가 파일 이름과 다르면 Err(사유).
fn read_file(path: &Path, id: &str) -> Result<Option<Preset>, String> {
    let size = fs::metadata(path).map_or(0, |m| m.len()); // 없음·실패는 아래 read 가 보고
    if size > MAX_FILE_BYTES {
        return Err(format!("size={size} over max={MAX_FILE_BYTES}"));
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("read kind={:?} {e}", e.kind())),
    };
    let json = serde_json::from_slice(&bytes).map_err(|e| format!("json {e}"))?;
    // shortcut: 변환 단계(STEPS)가 아직 없어 migrated_from 은 늘 None — 첫 단계 도입 때 .v<n>.bak 보관 추가.
    let p = migrate::read::<Preset>(json)
        .map_err(|e| format!("format {e}"))?
        .value;
    if p.id != id {
        return Err("id differs from file name".to_owned());
    }
    Ok(Some(p))
}

/// 저장 ID 형식: 소문자 16 hex.
pub(super) fn is_valid_id(id: &str) -> bool {
    id.len() == ID_HEX_LEN && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// 이름 중복(F3): 앞뒤 공백을 빼고 대소문자 무시, 같은 id(자기 자신)는 제외. 판정은 core.
pub(super) fn check_unique(all: &[Preset], p: &Preset) -> Result<(), Invalid> {
    let key = |s: &str| s.trim().to_lowercase();
    let others: Vec<String> = all
        .iter()
        .filter(|o| o.id != p.id)
        .map(|o| key(&o.name))
        .collect();
    let others: Vec<&str> = others.iter().map(String::as_str).collect();
    validate_preset_name_unique(&key(&p.name), &others)
}

/// 목록(이름순, 같은 이름은 id 순). 방향은 w·h 로 계산.
pub(super) fn list(store: &PresetStore) -> Result<Vec<PresetSummary>, AppError> {
    let mut items: Vec<PresetSummary> = store
        .all()?
        .into_iter()
        .map(|p| PresetSummary {
            orientation: match p.w.cmp(&p.h) {
                Ordering::Greater => "landscape",
                Ordering::Less => "portrait",
                Ordering::Equal => "square",
            },
            id: p.id,
            name: p.name,
            w: p.w,
            h: p.h,
        })
        .collect();
    // shortcut: 코드 포인트 순 비교(로캘 무관), 한글·영문 섞인 정렬이 어색하다는 요청이 오면 로캘 정렬로.
    items.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(items)
}

/// 저장. `id`(형식 검사 끝난 값)의 파일이 있으면 수정, 없거나 None 이면 새 id.
pub(super) fn save(store: &PresetStore, id: Option<String>, p: Preset) -> Result<Saved, AppError> {
    let _guard = store.lock();
    let id = id.filter(|id| store.exists(id));
    save_locked(store, id, p, &store.all()?)
}

/// 락 안: id 확정 → normalize → validate → 이름 중복 → 원자적 쓰기. `all` = 지금 저장된 프리셋.
fn save_locked(
    store: &PresetStore,
    id: Option<String>,
    mut p: Preset,
    all: &[Preset],
) -> Result<Saved, AppError> {
    p.id = match id {
        Some(id) => id,
        None => id::fresh(DIR, |k| store.exists(k), || id::new_id(DIR))?,
    };
    normalize_preset(&mut p);
    if let Some(invalid) = validate_preset(&p).first() {
        return Err(to_app_error(invalid, &p));
    }
    check_unique(all, &p).map_err(|invalid| to_app_error(&invalid, &p))?;
    store.write(&p)?;
    Ok(Saved {
        warnings: warnings(&p),
        preset: p,
    })
}

/// 복제(copy_name, 접미사 = language 카탈로그 문구 F14, 새 id, 저장과 같은 검사). 원본이 없으면 None.
pub(super) fn duplicate(
    store: &PresetStore,
    id: &str,
    language: &str,
) -> Result<Option<Saved>, AppError> {
    let lang = Lang::from_arg(language)?;
    let _guard = store.lock();
    let Some(mut p) = load(store, id)? else {
        return Ok(None);
    };
    let all = store.all()?;
    let names: Vec<&str> = all.iter().map(|o| o.name.as_str()).collect();
    let (one, nth) = (
        text_in(lang, "L_DEFAULT_COPY"),
        text_in(lang, "L_DEFAULT_COPY_N"),
    );
    p.name = copy_name(&p.name, &names, one, nth);
    save_locked(store, None, p, &all).map(Some)
}

/// 지웠으면 true. 형식 밖 id 는 404 성격이라 성공(false) + DEBUG.
pub(super) fn delete(store: &PresetStore, id: &str) -> Result<bool, AppError> {
    if !is_valid_id(id) {
        log::debug!(target: "presets", "delete ignored, id not in format id={:?}", id6(id));
        return Ok(false);
    }
    let _guard = store.lock();
    store.remove(id)
}

#[cfg(test)]
#[path = "store_tests.rs"]
pub(super) mod tests;
