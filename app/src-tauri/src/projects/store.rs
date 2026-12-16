// projects::store: `projects/<id>/{project.json, design.json, assets/}` 생성·목록·열기·저장·이름 변경·삭제(명세 F10, s4 §6).
// 쓰기는 storage::write_atomic·tmp::copy_asset 만 거치고 `lock()` 안에서 직렬화한다. 입력 검증은 호출자 몫(열 때 refit 만 여기서).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use popeditor_core::{refit, Design, Preset, ProjectMeta};
use serde::Serialize;

use super::store_fs::{
    broken, design_max, io_error, is_real_dir, is_valid_id, read_file, rel_dir, remove_path,
    rename_retrying, summarize, write_json,
};
use crate::error::{AppError, ErrorCode};
use crate::storage::{id, tmp, AssetKey};

pub(super) const DIR: &str = "projects";
const META_FILE: &str = "project.json";
const DESIGN_FILE: &str = "design.json";
const ASSETS_DIR: &str = "assets";
/// 프리셋 로고 위치 `<데이터>/presets/assets/`(design-format F3, popasset `preset` 영역과 같은 배치).
const PRESETS_DIR: &str = "presets";
/// 생성 중·삭제 중 폴더 접두어. 목록은 id 형식이 아닌 이름을 무시하고, 시작 때 [`ProjectStore::clean_staging`] 이 지운다.
const STAGING_PREFIX: &str = ".new-";
const TRASH_PREFIX: &str = ".del-";
/// 이보다 큰 project.json 은 읽지 않고 손상 취급(쓰기도 이 상한).
pub(super) const MAX_META_BYTES: u64 = 1 << 20;

/// 프로젝트 저장소(데이터 폴더 기준). 메모리 사본 없이 매번 파일을 읽는다.
pub(crate) struct ProjectStore {
    data_dir: PathBuf,
    dir: PathBuf,
    lock: Mutex<()>,
}

/// 목록 한 줄. `meta` 가 None 이면 열 수 없음(broken — 삭제만).
#[derive(Debug, Serialize)]
pub(crate) struct ListItem {
    pub(crate) id: String,
    pub(crate) meta: Option<ProjectMeta>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Opened {
    pub(crate) meta: ProjectMeta,
    pub(crate) design: Design,
}

impl ProjectStore {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            dir: data_dir.join(DIR),
            lock: Mutex::new(()),
        }
    }

    /// 생성·저장·이름 변경·삭제를 한 줄로 세운다(목록·열기는 잡지 않음 — 파일 쓰기는 rename 으로 원자적).
    pub(super) fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `id` 는 [`is_valid_id`] 를 통과한 값.
    pub(super) fn path(&self, id: &str) -> PathBuf {
        self.dir.join(id)
    }

    fn staging(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{STAGING_PREFIX}{id}"))
    }

    /// 새 id 를 붙여 `.new-<id>/` 에 자산 복사(첨부 = tmp, 로고 = presets/assets) → design.json → project.json 을
    /// 쓰고 `<id>/` 로 rename. 실패하면 `.new-<id>/` 를 지워 반쯤 만든 프로젝트를 남기지 않는다. 돌려주는 meta 는 새 id 를 가진다.
    pub(crate) fn create(
        &self,
        mut meta: ProjectMeta,
        design: &Design,
        attachments: &[AssetKey],
        logos: &[AssetKey],
    ) -> Result<ProjectMeta, AppError> {
        let _guard = self.lock();
        let taken = |k: &str| self.path(k).exists() || self.staging(k).exists();
        meta.id = id::fresh(DIR, taken, || id::new_id(DIR))?;
        let staging = self.staging(&meta.id);
        let result = self
            .fill_staging(&staging, &meta, design, attachments, logos)
            .and_then(|()| {
                fs::rename(&staging, self.path(&meta.id))
                    .map_err(|e| io_error("project rename failed", &rel_dir(&meta.id), &e))
            });
        if let Err(err) = result {
            let cleanup = remove_path(&staging).err();
            if let Some(e) = cleanup.filter(|e| e.kind() != io::ErrorKind::NotFound) {
                log::warn!(target: "projects", "staging cleanup failed dir={DIR}/{STAGING_PREFIX}{} kind={:?} err={e}", meta.id, e.kind());
            }
            return Err(err);
        }
        log::info!(target: "projects", "project created id={} attachments={} logos={}", meta.id, attachments.len(), logos.len());
        Ok(meta)
    }

    fn fill_staging(
        &self,
        staging: &Path,
        meta: &ProjectMeta,
        design: &Design,
        attachments: &[AssetKey],
        logos: &[AssetKey],
    ) -> Result<(), AppError> {
        let assets = staging.join(ASSETS_DIR);
        fs::create_dir_all(&assets)
            .map_err(|e| io_error("staging create failed", &rel_dir(&meta.id), &e))?;
        let sources = [
            (tmp::tmp_assets_dir(&self.data_dir), attachments),
            (self.data_dir.join(PRESETS_DIR).join(ASSETS_DIR), logos),
        ];
        for (from, keys) in sources {
            for key in keys {
                tmp::copy_asset(&from, &assets, key)?;
            }
        }
        write_json(staging, &meta.id, DESIGN_FILE, design, design_max())?;
        write_json(staging, &meta.id, META_FILE, meta, MAX_META_BYTES)
    }

    /// 프로젝트 폴더마다 project.json 만 읽는다(id 순). 읽기 실패·새 v·id 불일치 → broken, 한 줄 WARN.
    /// id 형식이 아닌 이름(`.new-*` 포함)·파일·링크는 무시, 읽는 사이 지워진 폴더는 건너뜀. 폴더가 없으면 빈 목록.
    pub(crate) fn list(&self) -> Result<Vec<ListItem>, AppError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                let err = AppError::new(ErrorCode::FileBroken, &[("file", DIR)]);
                let why = format_args!("project dir unreadable kind={:?} err={e}", e.kind());
                return Err(err.with_cause(why).fault());
            }
        };
        let (mut items, mut broken) = (Vec::new(), Vec::new());
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    broken.push(format!("entry: {e}"));
                    continue;
                }
            };
            let name = entry.file_name();
            let Some(id) = name.to_str().filter(|n| is_valid_id(n)) else {
                continue;
            };
            if !is_real_dir(&entry.path()) {
                continue;
            }
            let meta = match self.read_meta(id) {
                Ok(meta) => Some(meta),
                Err(_) if !is_real_dir(&entry.path()) => continue,
                Err(err) => {
                    broken.push(format!("{id}: {err}"));
                    None
                }
            };
            items.push(ListItem {
                id: id.to_owned(),
                meta,
            });
        }
        if !broken.is_empty() {
            log::warn!(target: "projects", "broken projects listed dir={DIR} count={} items={}", broken.len(), summarize(&broken));
        }
        items.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(items)
    }

    /// 없거나 형식 밖 id·링크·읽는 사이 지워짐 = None. 손상(project.json·design.json) = E_FILE_BROKEN(fault, ERROR).
    pub(crate) fn open(&self, id: &str) -> Result<Option<Opened>, AppError> {
        let Some(meta) = self.existing_meta(id)? else {
            return Ok(None);
        };
        let path = self.path(id).join(DESIGN_FILE);
        let design = self.read_or_gone(id, DESIGN_FILE, || read_file(&path, design_max()))?;
        Ok(design.map(|design| Opened { meta, design }))
    }

    /// 열기 + canvas ≠ 프리셋 복사본이면 락 안에서 다시 읽어 재확인 → WARN → 복사본 크기로 refit → `check` →
    /// design.json 만 다시 쓴다(s4 §6, project.json·updatedAt 그대로). 쓰기·검사 실패는 열기 실패(E_SAVE·E_FORMAT).
    pub(crate) fn open_and_repair(
        &self,
        id: &str,
        check: impl FnOnce(&Design, &Preset) -> Result<(), AppError>,
    ) -> Result<Option<Opened>, AppError> {
        match self.open(id)? {
            Some(opened) if !fits(&opened) => {}
            other => return Ok(other),
        }
        let _guard = self.lock();
        let opened = match self.open(id)? {
            Some(opened) if !fits(&opened) => opened,
            other => return Ok(other),
        };
        let (c, p) = (&opened.design.canvas, &opened.meta.preset);
        log::warn!(target: "projects", "canvas differs from preset copy, refit and rewrite id={id} canvas={}x{} preset={}x{}", c.w, c.h, p.w, p.h);
        let design = refit(opened.design, p.w, p.h);
        check(&design, &opened.meta.preset)?;
        write_json(&self.path(id), id, DESIGN_FILE, &design, design_max())?;
        Ok(Some(Opened { design, ..opened }))
    }

    /// 자동 저장·재적용: `edit`(검사·메타 수정, Err 면 아무것도 쓰지 않음) → design.json 원자적 쓰기 →
    /// project.json(`updatedAt = now`). 없으면 None, 쓰기 실패 = E_SAVE.
    pub(crate) fn save_design(
        &self,
        id: &str,
        design: &Design,
        now: &str,
        edit: impl FnOnce(&mut ProjectMeta) -> Result<(), AppError>,
    ) -> Result<Option<ProjectMeta>, AppError> {
        let _guard = self.lock();
        let Some(mut meta) = self.existing_meta(id)? else {
            return Ok(None);
        };
        edit(&mut meta)?;
        write_json(&self.path(id), id, DESIGN_FILE, design, design_max())?;
        meta.updated_at = now.to_owned();
        write_json(&self.path(id), id, META_FILE, &meta, MAX_META_BYTES)?;
        log::debug!(target: "projects", "design saved id={id}");
        Ok(Some(meta))
    }

    /// 이름(검증 끝난 값)과 `updatedAt = now` 를 project.json 에 쓴다. 없으면 None.
    pub(crate) fn rename(
        &self,
        id: &str,
        name: &str,
        now: &str,
    ) -> Result<Option<ProjectMeta>, AppError> {
        let _guard = self.lock();
        let Some(mut meta) = self.existing_meta(id)? else {
            return Ok(None);
        };
        meta.name = name.to_owned();
        meta.updated_at = now.to_owned();
        write_json(&self.path(id), id, META_FILE, &meta, MAX_META_BYTES)?;
        log::info!(target: "projects", "project renamed id={id}");
        Ok(Some(meta))
    }

    /// 그 폴더만(broken 도) `.del-<id>` 로 rename(PermissionDenied 는 짧게 재시도, 실패 = 그대로·E_SAVE) → 지움(실패 WARN, 시작 때 정리). 없거나 형식 밖 id = false.
    pub(crate) fn delete(&self, id: &str) -> Result<bool, AppError> {
        self.delete_with(id, |from, to| fs::rename(from, to))
    }

    fn delete_with(
        &self,
        id: &str,
        rename: impl FnMut(&Path, &Path) -> io::Result<()>,
    ) -> Result<bool, AppError> {
        if !is_valid_id(id) {
            log::debug!(target: "projects", "delete ignored, id not in format");
            return Ok(false);
        }
        let _guard = self.lock();
        let trash = self.dir.join(format!("{TRASH_PREFIX}{id}"));
        match rename_retrying(&self.path(id), &trash, rename) {
            Ok(1) => {}
            Ok(n) => log::warn!(target: "projects", "delete rename retried id={id} tries={n}"),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(io_error("project delete failed", &rel_dir(id), &e)),
        }
        if let Err(e) = remove_path(&trash) {
            log::warn!(target: "projects", "trash cleanup failed, retried at next start dir={DIR}/{TRASH_PREFIX}{id} kind={:?} err={e}", e.kind());
        }
        log::info!(target: "projects", "project deleted id={id}");
        Ok(true)
    }

    /// 시작 때 1회: 끝나지 못한 생성·삭제의 `.new-*`·`.del-*` 를 지운다. 하나라도 못 지우면 E_SAVE(path `projects`).
    pub(crate) fn clean_staging(&self) -> Result<(), AppError> {
        let _guard = self.lock();
        let result = fs::read_dir(&self.dir).and_then(|entries| {
            let mut failed = Vec::new();
            for entry in entries {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with(STAGING_PREFIX) || name.starts_with(TRASH_PREFIX) {
                    if let Err(e) = remove_path(&entry.path()) {
                        failed.push(format!("{name:?}: {e}"));
                    }
                }
            }
            Ok(failed)
        });
        match result {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io_error("staging scan failed", DIR, &e)),
            Ok(failed) if failed.is_empty() => {
                log::debug!(target: "projects", "staging cleaned dir={DIR}");
                Ok(())
            }
            Ok(failed) => Err(AppError::new(ErrorCode::Save, &[("path", DIR)]).with_cause(
                format_args!(
                    "staging cleanup failed count={} items={failed:?}",
                    failed.len()
                ),
            )),
        }
    }

    /// 형식 밖 id·폴더 없음·링크 = None. project.json 손상 = E_FILE_BROKEN(fault, ERROR).
    pub(super) fn existing_meta(&self, id: &str) -> Result<Option<ProjectMeta>, AppError> {
        if !is_valid_id(id) || !is_real_dir(&self.path(id)) {
            return Ok(None);
        }
        self.read_or_gone(id, META_FILE, || self.read_meta(id))
    }

    /// 읽기 실패 뒤 폴더가 없어졌으면(락 없는 목록·열기 사이에 삭제) None, 남아 있으면 손상.
    fn read_or_gone<T>(
        &self,
        id: &str,
        file: &str,
        read: impl FnOnce() -> Result<T, String>,
    ) -> Result<Option<T>, AppError> {
        match read() {
            Ok(value) => Ok(Some(value)),
            Err(_) if !is_real_dir(&self.path(id)) => Ok(None),
            Err(err) => Err(broken(id, file, &err)),
        }
    }

    /// project.json 이 없거나·크기 초과·JSON·형식 버전 오류·내용 id ≠ 폴더 이름이면 Err(사유).
    fn read_meta(&self, id: &str) -> Result<ProjectMeta, String> {
        let meta = read_file::<ProjectMeta>(&self.path(id).join(META_FILE), MAX_META_BYTES)?;
        if meta.id != id {
            return Err("id differs from folder name".to_owned());
        }
        Ok(meta)
    }
}

/// 프리셋 복사본 크기와 canvas 가 같으면 true(다르면 재적용이 두 파일 사이에서 끊긴 상태).
fn fits(o: &Opened) -> bool {
    (o.design.canvas.w, o.design.canvas.h) == (o.meta.preset.w, o.meta.preset.h)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
