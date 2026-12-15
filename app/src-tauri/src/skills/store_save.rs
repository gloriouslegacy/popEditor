// skills::store::save: 내 스킬 저장 — 새로 만들기·편집·이름 바꾸기(F15 무결성·상태 변화, s56-structure §1-2 skills_save).
// 이름 바꾸기 = 새 폴더에 쓴 뒤 옛 폴더 지움. 실패하면 새 폴더를 지워 옛 것만 남긴다.
use std::fs;
use std::io;
use std::path::Path;

use popeditor_core::limits;

use super::{
    io_error, readonly, remove_folder, remove_skill_md, save_error, Skill, SkillStore, DIR, FILE,
};
use crate::error::{AppError, ErrorCode};
use crate::skills::builtin;
use crate::skills::frontmatter::{join, write, Meta};
use crate::skills::rules;
use crate::storage;

/// 새 앞머리의 틀. `write` 가 없는 칸을 맨 앞에 넣어 metadata 뒤로 밀리지 않게 name·description 줄을 먼저 둔다.
const NEW_FRONT: &str = "name: \"\"\ndescription: \"\"\n";

impl SkillStore {
    /// 새로 만들기(`old_name` None)·편집·이름 바꾸기. 검사 순서: 기본 스킬 대상 E_READONLY → `rules::check`
    /// (기본 이름 E_DUP_NAME 포함) → 다른 스킬과 같은 이름 E_DUP_NAME → 새로 만들 때 상한 E_TOO_MANY.
    /// 옛 SKILL.md 앞머리를 읽을 수 있으면 우리 칸만 바꿔 모르는 줄을 그대로 둔다(T15.9). 없는 `old_name` 은 새로 만들기.
    pub(crate) fn save(
        &self,
        meta: Meta,
        body: &str,
        old_name: Option<&str>,
    ) -> Result<Skill, AppError> {
        if old_name.is_some_and(|o| builtin::get(o).is_some()) {
            return Err(readonly());
        }
        rules::check(&meta, body)?;
        let _guard = self.lock();
        let folders = self.folders()?;
        let find = |n: &str| folders.iter().find(|f| f.eq_ignore_ascii_case(n)).cloned();
        let old = old_name.and_then(find);
        if find(&meta.name).is_some_and(|f| old.as_ref() != Some(&f)) {
            return Err(AppError::new(ErrorCode::DupName, &[]));
        }
        let max = limits::get().skills_mine_max;
        if old.is_none() && folders.len() >= max {
            let n = max.to_string();
            let params = [("field", DIR), ("n", n.as_str())];
            return Err(AppError::new(ErrorCode::TooMany, &params));
        }
        let bytes = join(&self.front_for(old.as_deref(), &meta)?, body);
        let renamed = match old {
            Some(o) if o.eq_ignore_ascii_case(&meta.name) => {
                let file = self.dir.join(o).join(FILE);
                storage::write_atomic(&file, bytes.as_bytes())
                    .map_err(|e| io_error("write", &e))?;
                false
            }
            old => {
                self.write_new(&meta.name, bytes.as_bytes(), old.as_deref())?;
                old.is_some()
            }
        };
        log::debug!(target: "skills", "skill saved renamed={renamed}");
        Ok(Skill {
            meta,
            body: body.to_owned(),
            builtin: false,
        })
    }

    /// 옛 SKILL.md 앞머리를 읽고 고칠 수 있으면 우리 칸만 바꾸고, 아니면 새 앞머리.
    fn front_for(&self, old: Option<&str>, meta: &Meta) -> Result<String, AppError> {
        if let Some((front, _)) = old.and_then(|f| self.load(f).ok()) {
            match write(&front, meta) {
                Ok(front) => return Ok(front),
                Err(e) => {
                    log::warn!(target: "skills", "old front not rewritable, new front used cause={e:?}")
                }
            }
        }
        write(NEW_FRONT, meta).map_err(|e| save_error(format!("front {e:?}")))
    }

    /// 새 폴더에 쓰고, 이름 바꾸기면 옛 폴더를 지운다. 어디서든 실패하면 새 폴더를 지워 옛 것만 남긴다(E_SAVE).
    /// SKILL.md 없는 껍데기 폴더를 다시 쓴 경우는 원래 있던 폴더라 새 SKILL.md 만 지운다.
    fn write_new(&self, name: &str, bytes: &[u8], old: Option<&str>) -> Result<(), AppError> {
        let path = self.dir.join(name);
        let made = make_dir(&self.dir, &path).map_err(|e| io_error("mkdir", &e))?;
        let done = storage::write_atomic(&path.join(FILE), bytes)
            .map_err(|e| ("write", e))
            .and_then(|()| match old {
                Some(o) => remove_folder(&self.dir.join(o)).map_err(|e| ("remove old", e)),
                None => Ok(()),
            });
        let Err((step, e)) = done else {
            return Ok(());
        };
        let undone = if made {
            remove_folder(&path)
        } else {
            remove_skill_md(&path)
        };
        let undo = match undone {
            Ok(()) => "ok".to_owned(),
            Err(u) => format!("kind={:?}", u.kind()),
        };
        let cause = format!("{step} kind={:?} {e} undo={undo}", e.kind());
        Err(save_error(cause))
    }
}

/// 새 폴더를 만들면 true. 같은 이름의 진짜 폴더(링크 아님, `folders` 가 세지 않은 껍데기)가 있으면 그대로 쓰고 false.
fn make_dir(root: &Path, path: &Path) -> io::Result<bool> {
    fs::create_dir_all(root)?;
    match fs::create_dir(path) {
        Ok(()) => Ok(true),
        Err(e)
            if e.kind() == io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) =>
        {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}
