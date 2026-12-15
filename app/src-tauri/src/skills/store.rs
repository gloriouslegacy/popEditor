// skills::store: 데이터 폴더 `skills/<이름>/SKILL.md` 목록·읽기·저장·이름 바꾸기·삭제·켜기(F15, s56-structure §1-1). 기본 스킬(읽기 전용)과 합쳐 보이고 그 켜기만 settings `skills.builtin` 에.
// 경로 조각은 폴더 훑기로 찾은 이름이거나 rules::check 를 통과한 이름뿐이라 `skills/` 밖으로 나가지 않는다.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use popeditor_core::limits;

use super::builtin::{self, Builtin};
use super::frontmatter::{join, read, split, write, Meta};
use super::rules;
use crate::error::{AppError, ErrorCode};
use crate::settings::SettingsStore;
use crate::storage;

const DIR: &str = "skills";
const FILE: &str = "SKILL.md";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Skill {
    pub(crate) meta: Meta,
    pub(crate) body: String,
    pub(crate) builtin: bool,
}

/// 스킬 저장소(boot 가 데이터 폴더로 만들어 manage). 메모리 사본 없이 매번 파일을 읽는다.
pub(crate) struct SkillStore {
    dir: PathBuf,
    /// 저장·삭제·이름 바꾸기·켜기를 한 줄로 세운다. list·get 은 락 밖 읽기(쓰기는 rename 으로 원자적)라 이름 바꾸기 도중(새 폴더 쓰기 뒤·옛 폴더 지우기 전) 옛·새 이름이 잠깐 함께 보일 수 있다.
    lock: Mutex<()>,
}

impl SkillStore {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join(DIR),
            lock: Mutex::new(()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 기본 4종(`BUILTIN_NAMES` 순) + 읽을 수 있는 내 스킬(폴더 이름순). 손상된 내 스킬은 빼고 WARN 한 줄
    /// (폴더 이름 없이 까닭 고정 글별 개수만 — 줄 길이가 폴더 수에 비례하지 않게).
    pub(crate) fn list(&self, settings: &SettingsStore) -> Result<Vec<Skill>, AppError> {
        let prefs = settings.get().skills;
        let mut out: Vec<Skill> = builtin::all()
            .iter()
            .map(|b| from_builtin(b, prefs.builtin_enabled(b.name)))
            .collect();
        let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
        for folder in self.folders()? {
            let why = match self.load(&folder) {
                Ok((_, s)) if out.iter().any(|o| o.meta.name == s.meta.name) => {
                    "same name as another folder".to_owned()
                }
                Ok((_, s)) => {
                    out.push(s);
                    continue;
                }
                Err(why) => why,
            };
            *reasons.entry(why).or_default() += 1;
        }
        if !reasons.is_empty() {
            let skipped: usize = reasons.values().sum();
            log::warn!(target: "skills", "broken skills left out of list skipped={skipped} reasons={reasons:?}");
        }
        Ok(out)
    }

    /// 이름(대소문자 무시)의 스킬. 없으면 None, 내 스킬이 손상이면 E_FILE_BROKEN(file SKILL.md, 까닭은 원인).
    pub(crate) fn get(
        &self,
        settings: &SettingsStore,
        name: &str,
    ) -> Result<Option<Skill>, AppError> {
        if let Some(b) = builtin::get(name) {
            let on = settings.get().skills.builtin_enabled(b.name);
            return Ok(Some(from_builtin(b, on)));
        }
        match self.find(name)? {
            Some(folder) => self.load(&folder).map(|(_, s)| Some(s)).map_err(broken),
            None => Ok(None),
        }
    }

    /// 같은 이름(대소문자 무시)의 내 스킬 폴더가 있는지 — 손상 폴더 포함, 기본 스킬은 보지 않는다.
    pub(crate) fn exists(&self, name: &str) -> Result<bool, AppError> {
        Ok(self.find(name)?.is_some())
    }

    /// 기본 스킬 E_READONLY. 없으면 아무것도 하지 않는다(멱등).
    pub(crate) fn delete(&self, name: &str) -> Result<(), AppError> {
        if builtin::get(name).is_some() {
            return Err(readonly());
        }
        let _guard = self.lock();
        let Some(folder) = self.find(name)? else {
            return Ok(());
        };
        remove_folder(&self.dir.join(folder)).map_err(|e| io_error("delete", &e))
    }

    /// 기본 4종은 settings `skills.builtin`(4종 이름만 넘김), 내 스킬은 앞머리 `popeditor-enabled` 만 바꾼다. 없으면 None.
    pub(crate) fn set_enabled(
        &self,
        settings: &SettingsStore,
        name: &str,
        on: bool,
    ) -> Result<Option<Skill>, AppError> {
        let _guard = self.lock();
        if let Some(b) = builtin::get(name) {
            settings.set_skill_builtin(b.name, on)?;
            return Ok(Some(from_builtin(b, on)));
        }
        let Some(folder) = self.find(name)? else {
            return Ok(None);
        };
        let (front, mut skill) = self.load(&folder).map_err(broken)?;
        skill.meta.enabled = on;
        let front = write(&front, &skill.meta).map_err(|e| broken(format!("front {e:?}")))?;
        let file = self.dir.join(folder).join(FILE);
        storage::write_atomic(&file, join(&front, &skill.body).as_bytes())
            .map_err(|e| io_error("write", &e))?;
        Ok(Some(skill))
    }

    fn find(&self, name: &str) -> Result<Option<String>, AppError> {
        Ok(self
            .folders()?
            .into_iter()
            .find(|f| f.eq_ignore_ascii_case(name)))
    }

    /// `skills/` 안 SKILL.md 자리가 있는(손상 포함) 진짜 폴더 이름(UTF-8, 이름순). 링크·파일과 SKILL.md 없는
    /// 폴더(삭제 뒤 사용자 파일만 남은 껍데기)는 무시해 상한·같은 이름에 세지 않고, `skills/` 가 없으면 빈 목록.
    fn folders(&self) -> Result<Vec<String>, AppError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(dir_error(&e)),
        };
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| dir_error(&e))?;
            if is_skill_dir(&entry) {
                out.extend(entry.file_name().into_string().ok());
            }
        }
        out.sort();
        Ok(out)
    }

    /// 폴더 하나의 SKILL.md 를 크기 먼저 보고 읽어 검사한다 → (앞머리, 스킬). Err = 고정 글·숫자만(값 원문 없음).
    fn load(&self, folder: &str) -> Result<(String, Skill), String> {
        let file = self.dir.join(folder).join(FILE);
        let l = limits::get();
        let cap = (l.skill_frontmatter_max_bytes + l.skill_body_max_bytes) as u64;
        let stat = fs::symlink_metadata(&file).map_err(|e| format!("stat kind={:?}", e.kind()))?;
        if !stat.file_type().is_file() {
            return Err("SKILL.md not a regular file".to_owned());
        }
        let mut bytes = Vec::new();
        if stat.len() <= cap {
            fs::File::open(&file)
                .and_then(|f| f.take(cap + 1).read_to_end(&mut bytes))
                .map_err(|e| format!("read kind={:?}", e.kind()))?;
        }
        if stat.len() > cap || bytes.len() as u64 > cap {
            return Err(format!("size over max={cap}"));
        }
        let (front, body) = split(&bytes).map_err(|e| format!("front {e:?}"))?;
        let meta = read(&front).map_err(|e| format!("front {e:?}"))?;
        if !meta.name.eq_ignore_ascii_case(folder) {
            return Err("name differs from folder".to_owned());
        }
        rules::check(&meta, body).map_err(|e| format!("rules {e}"))?;
        let body = body.to_owned();
        let skill = Skill {
            meta,
            body,
            builtin: false,
        };
        Ok((front, skill))
    }
}

fn from_builtin(b: &Builtin, enabled: bool) -> Skill {
    let meta = read(&b.front).expect("builtin front is checked at first use");
    Skill {
        meta: Meta { enabled, ..meta },
        body: b.body.to_owned(),
        builtin: true,
    }
}

/// 링크 아닌 폴더 안에 SKILL.md 자리가 찼는지. 종류·읽기 오류(권한 등)는 있는 것으로 본다 — 덮어쓰기를 막는 쪽.
fn is_skill_dir(entry: &fs::DirEntry) -> bool {
    let dir = entry.path();
    let kind = entry
        .file_type()
        .or_else(|_| fs::symlink_metadata(&dir).map(|m| m.file_type()));
    kind.map_or(true, |t| t.is_dir())
        && !matches!(fs::symlink_metadata(dir.join(FILE)), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// SKILL.md 를 지운다(없어도 됨).
fn remove_skill_md(dir: &Path) -> io::Result<()> {
    match fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// SKILL.md 를 지우고(없어도 됨) 폴더는 비었을 때만 지운다. 다른 파일이 남아 폴더를 못 지우면 WARN 만.
fn remove_folder(path: &Path) -> io::Result<()> {
    remove_skill_md(path)?;
    if let Err(e) = fs::remove_dir(path) {
        log::warn!(target: "skills", "skill folder kept, other files left kind={:?}", e.kind());
    }
    Ok(())
}

fn readonly() -> AppError {
    AppError::new(ErrorCode::ReadOnly, &[])
}

/// 오류 params 에는 고정 글만(F14 — 스킬 이름·경로는 원인에도 넣지 않음).
fn broken(cause: String) -> AppError {
    AppError::new(ErrorCode::FileBroken, &[("file", FILE)])
        .with_cause(cause)
        .fault()
}

fn dir_error(e: &io::Error) -> AppError {
    AppError::new(ErrorCode::FileBroken, &[("file", DIR)])
        .with_cause(format!("dir kind={:?} {e}", e.kind()))
        .fault()
}

fn save_error(cause: String) -> AppError {
    AppError::new(ErrorCode::Save, &[("path", DIR)]).with_cause(cause)
}

fn io_error(step: &str, e: &io::Error) -> AppError {
    save_error(format!("{step} kind={:?} {e}", e.kind()))
}

#[path = "store_save.rs"]
mod save;

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
