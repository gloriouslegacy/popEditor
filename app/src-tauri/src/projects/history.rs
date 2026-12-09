// projects::history: 프로젝트별 대화 기록 chat.json·되돌리기 undo.json 저장소(design-format F7-1·F7-2·F7-5).
// 쓰기 함수는 호출자가 `lock()` 을 잡고(가드를 인자로 받음) `existing_meta` 로 확인한 id 로 부른다(쓰기 순서·종단 로그는 edit 명령 몫, F7-4).
// 항목 검증·정리(validate_chat_entry·normalize_chat_entry)도 호출자 몫. 쓰기는 storage 원자적 쓰기(write_json)만.

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::MutexGuard;

use popeditor_core::migrate::{self, Format, MigrateError};
use popeditor_core::{
    limits, normalize_chat_entry, push_entry, undo_canvas_differs, validate_chat_entry,
    validate_design, ChatEntry, ChatFile, Design, Preset, UndoFile,
};
use serde::Serialize;

use super::store::ProjectStore;
use super::store_fs::{format_reason, io_error, read_json, rel, write_json};
use crate::error::AppError;

const CHAT_FILE: &str = "chat.json";
const CHAT_BAD_FILE: &str = "chat.json.bad";
const UNDO_FILE: &str = "undo.json";

/// `projects_history` 응답.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct History {
    pub(super) chat: Vec<ChatEntry>,
    pub(super) can_undo: bool,
}

/// 기록 한 번 뒤 항목 수·버린 항목 수(edit 명령의 `edit recorded` 로그용).
#[derive(Debug, PartialEq)]
pub(super) struct Appended {
    pub(super) entries: usize,
    pub(super) dropped: usize,
}

/// chat.json 상태. 손상 = 다음 쓰기 때 `.bad` 로 옮김, 새 v = 쓰기 건너뜀.
#[derive(Debug, PartialEq)]
enum ChatState {
    Fine,
    Broken,
    Newer,
}

/// 읽지 못한(또는 쓰지 않을) 까닭. Display = 로그 칸.
enum Unread {
    Missing,
    Broken(String),
    Newer(u64),
    Canvas,
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("reason=missing"),
            Self::Broken(why) => write!(f, "reason=broken err={why}"),
            Self::Newer(v) => write!(f, "reason=newer v={v}"),
            Self::Canvas => f.write_str("reason=canvas"),
        }
    }
}

impl ProjectStore {
    /// 열 때: 기록(없음·손상·새 v = 빈 기록)과 되돌리기 가능 여부. 없거나 형식 밖 id = None, project.json 손상 = E_FILE_BROKEN.
    pub(super) fn history(&self, id: &str) -> Result<Option<History>, AppError> {
        let Some(meta) = self.existing_meta(id)? else {
            return Ok(None);
        };
        Ok(Some(History {
            chat: self.read_chat(id).0,
            can_undo: self.read_undo(id, &meta.preset).is_some(),
        }))
    }

    /// 항목 1개를 붙인다. 줄 상한(`chatLinesMax`)을 넘으면 오래된 항목째 버린다. 새 v = 쓰지 않고 None(새 앱 데이터 보호).
    /// 손상 = `chat.json.bad` 로 옮긴(있으면 덮음) 뒤 새 파일. 옮기기·쓰기 실패 = E_SAVE. `_lock` = [`ProjectStore::lock`] 보유 증거.
    pub(super) fn append_chat(
        &self,
        _lock: &MutexGuard<'_, ()>,
        id: &str,
        entry: ChatEntry,
    ) -> Result<Option<Appended>, AppError> {
        let dir = self.path(id);
        let (mut entries, state) = self.read_chat(id);
        match state {
            ChatState::Newer => return Ok(None),
            ChatState::Broken => fs::rename(dir.join(CHAT_FILE), dir.join(CHAT_BAD_FILE))
                .map_err(|e| io_error("chat quarantine failed", &rel(id, CHAT_BAD_FILE), &e))?,
            ChatState::Fine => {}
        }
        let dropped = push_entry(&mut entries, entry, limits::get().chat_lines_max);
        let n = entries.len();
        let chat = ChatFile {
            v: current_v::<ChatFile>(),
            entries,
        };
        write_json(&dir, id, CHAT_FILE, &chat, chat_max())?;
        log::debug!(target: "projects", "chat written project={} entries={n} dropped={dropped}", short(id));
        Ok(Some(Appended {
            entries: n,
            dropped,
        }))
    }

    /// 적용 직전 시안을 undo.json 에 덮어쓴다(1단계). 읽기 상한 초과 = E_FILE_SIZE(안 씀), 쓰기 실패 = E_SAVE.
    pub(super) fn write_undo(
        &self,
        _lock: &MutexGuard<'_, ()>,
        id: &str,
        at: &str,
        design: Design,
    ) -> Result<(), AppError> {
        let undo = UndoFile {
            v: current_v::<UndoFile>(),
            at: at.to_owned(),
            design,
        };
        write_json(&self.path(id), id, UNDO_FILE, &undo, chat_max())
    }

    /// 되돌릴 시안. 없음 = None(로그 없음). 손상·새 v·canvas ≠ preset·`validate_design` 실패 = None + WARN
    /// (파일은 지우지 않음 — 다음 AI 적용 때 덮어씀).
    pub(super) fn read_undo(&self, id: &str, preset: &Preset) -> Option<UndoFile> {
        let read = read::<UndoFile>(&self.path(id).join(UNDO_FILE)).and_then(|undo| {
            if undo_canvas_differs(&undo, preset) {
                return Err(Unread::Canvas);
            }
            let invalid = validate_design(&undo.design, preset);
            if invalid.is_empty() {
                Ok(undo)
            } else {
                Err(Unread::Broken(format!("invalid {invalid:?}")))
            }
        });
        match read {
            Ok(undo) => Some(undo),
            Err(Unread::Missing) => None,
            Err(why) => {
                log::warn!(target: "projects", "undo ignored project={} {why}", short(id));
                None
            }
        }
    }

    /// undo.json 을 지운다. 없으면 성공(멱등). 실패 = E_SAVE.
    pub(super) fn remove_undo(&self, _lock: &MutexGuard<'_, ()>, id: &str) -> Result<(), AppError> {
        match fs::remove_file(self.path(id).join(UNDO_FILE)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                Err(io_error("undo remove failed", &rel(id, UNDO_FILE), &e))
            }
            _ => Ok(()),
        }
    }

    /// 없음 = 빈 기록(로그 없음). 손상·새 v = 빈 기록 + WARN. `validate_chat_entry` 실패 항목은 버리고 WARN 한 줄,
    /// 남은 항목은 저장 때와 같이 정리(`normalize_chat_entry`).
    fn read_chat(&self, id: &str) -> (Vec<ChatEntry>, ChatState) {
        match read::<ChatFile>(&self.path(id).join(CHAT_FILE)) {
            Ok(mut chat) => {
                let read = chat.entries.len();
                chat.entries.retain(|e| validate_chat_entry(e).is_empty());
                let dropped = read - chat.entries.len();
                if dropped > 0 {
                    log::warn!(target: "projects", "chat entries dropped, invalid project={} count={dropped}", short(id));
                }
                chat.entries.iter_mut().for_each(normalize_chat_entry);
                (chat.entries, ChatState::Fine)
            }
            Err(Unread::Missing) => (Vec::new(), ChatState::Fine),
            Err(why) => {
                log::warn!(target: "projects", "chat unreadable project={} {why}", short(id));
                let state = match why {
                    Unread::Newer(_) => ChatState::Newer,
                    _ => ChatState::Broken,
                };
                (Vec::new(), state)
            }
        }
    }
}

/// 크기 상한 읽기 → JSON → `migrate::read`. 새 v 는 손상과 따로 돌려준다. 링크(끊긴 링크 포함)는 없음이 아니라 손상.
fn read<T: Format>(path: &Path) -> Result<T, Unread> {
    if fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return Err(Unread::Missing);
    }
    let json = read_json(path, chat_max()).map_err(Unread::Broken)?;
    // shortcut: 변환 단계(STEPS)가 아직 없어 migrated_from 은 늘 None — 첫 단계 도입 때 chat 의 .v<n>.bak 보관 추가(F6).
    match migrate::read::<T>(json) {
        Ok(loaded) => Ok(loaded.value),
        Err(MigrateError::Newer { v }) => Err(Unread::Newer(v)),
        Err(e) => Err(Unread::Broken(format_reason(&e))),
    }
}

/// chat.json·undo.json 읽기·쓰기 상한(limits `chatFileMaxBytes`).
fn chat_max() -> u64 {
    limits::get().chat_file_max_bytes as u64
}

/// 쓰는 형식 버전 = 변환 단계 수 + 1(migrate 규칙).
fn current_v<T: Format>() -> u32 {
    T::STEPS.len() as u32 + 1
}

/// 로그용 프로젝트 id 앞 6자(F7-5).
fn short(id: &str) -> &str {
    id.get(..6).unwrap_or(id)
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
