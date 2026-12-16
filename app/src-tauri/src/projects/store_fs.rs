// projects::store 의 파일 입출력 도우미: 상한 읽기·원자적 JSON 쓰기·링크 안 따르는 삭제·실제 폴더 확인·id 형식,
// 오류 번역(상대 경로만 params 에)과 손상 목록 로그 요약. 로그는 남기지 않고 원인을 실어 올린다(D6-1).

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::thread;
use std::time::Duration;

use popeditor_core::migrate::{self, Format, MigrateError};
use serde::Serialize;

use super::store::DIR;
use crate::error::{AppError, ErrorCode};
use crate::storage;

const ID_HEX_LEN: usize = 16;
/// 손상 목록 로그: 항목마다 이 글자 수까지, 이 개수까지(나머지는 "+N more").
const LOGGED_CHARS: usize = 200;
const LOGGED_ITEMS: usize = 20;
/// 폴더 rename 이 PermissionDenied 면 이 횟수까지 이 간격으로 다시 시도(Windows 에서 락 없는 읽기가 안 파일을 잠깐 열고 있을 때).
pub(super) const RENAME_TRIES: u32 = 5;
const RENAME_RETRY_DELAY: Duration = Duration::from_millis(20);

/// 데이터 폴더 기준 상대 이름(절대 경로는 오류 params 에 넣지 않음).
pub(super) fn rel(id: &str, file: &str) -> String {
    format!("{DIR}/{id}/{file}")
}

pub(super) fn rel_dir(id: &str) -> String {
    format!("{DIR}/{id}")
}

/// 자기 저장 파일 손상 = E_FILE_BROKEN(fault, 사유는 원인으로 — 로그는 호출자 종단 한 줄).
pub(super) fn broken(id: &str, file: &str, err: &str) -> AppError {
    let e = AppError::new(ErrorCode::FileBroken, &[("file", &rel(id, file))]);
    e.with_cause(format_args!("project unreadable err={err}"))
        .fault()
}

/// I/O 실패 → E_SAVE(path = 상대 경로) + 원인(로그는 호출자 종단 한 줄).
pub(super) fn io_error(what: &str, rel_path: &str, e: &io::Error) -> AppError {
    AppError::new(ErrorCode::Save, &[("path", rel_path)])
        .with_cause(format_args!("{what} kind={:?} err={e}", e.kind()))
}

/// design.json 읽기·쓰기 상한(limits `designFileMaxBytes`).
pub(super) fn design_max() -> u64 {
    popeditor_core::limits::get().design_file_max_bytes as u64
}

/// 저장할 JSON 바이트. `max`(그 파일의 읽기 상한)를 넘으면 E_FILE_SIZE — 다음 열기에서 읽기 거부될 파일은 쓰지 않는다.
pub(super) fn to_json(
    id: &str,
    file: &str,
    value: &impl Serialize,
    max: u64,
) -> Result<Vec<u8>, AppError> {
    let bytes = serde_json::to_vec_pretty(value).expect("stored formats always serialize to JSON");
    if bytes.len() as u64 > max {
        let limit = (max >> 20).to_string();
        let err = AppError::new(
            ErrorCode::FileSize,
            &[("file", &rel(id, file)), ("limit", &limit)],
        );
        return Err(err.with_cause(format_args!(
            "project write over max bytes={} max={max}",
            bytes.len()
        )));
    }
    Ok(bytes)
}

/// [`to_json`] → `folder/<file>` 원자적 쓰기. 오류 경로는 최종 위치(`projects/<id>/<file>`) 기준.
pub(super) fn write_json(
    folder: &Path,
    id: &str,
    file: &str,
    value: &impl Serialize,
    max: u64,
) -> Result<(), AppError> {
    let bytes = to_json(id, file, value, max)?;
    storage::write_atomic(&folder.join(file), &bytes)
        .map_err(|e| io_error("project write failed", &rel(id, file), &e))
}

/// [`read_json`] → `migrate::read`(새 v·v 없음·타입 오류). 실패 = Err(사유).
pub(super) fn read_file<T: Format>(path: &Path, max: u64) -> Result<T, String> {
    let json = read_json(path, max)?;
    // shortcut: 변환 단계(STEPS)가 아직 없어 migrated_from 은 늘 None — 첫 단계 도입 때 .v<n>.bak 보관 추가.
    migrate::read::<T>(json)
        .map(|loaded| loaded.value)
        .map_err(|e| format_reason(&e))
}

/// `migrate::read` 실패 사유. serde 문구는 값 조각을 담으므로 종류·줄·열만.
pub(super) fn format_reason(e: &MigrateError) -> String {
    match e {
        MigrateError::Invalid(e) => json_reason("format invalid", e),
        other => format!("format {other}"),
    }
}

fn json_reason(what: &str, e: &serde_json::Error) -> String {
    let (class, line, column) = (e.classify(), e.line(), e.column());
    format!("{what} class={class:?} line={line} column={column}")
}

/// 열기 전 링크를 따르지 않고 일반 파일인지 확인(링크·FIFO·폴더 거부) → 열기 → 다시 확인 →
/// `max + 1` 바이트까지만 읽음(크기 상한) → JSON. 실패 = Err(사유, 파일 내용 없음).
/// 확인과 열기 사이 교체는 막지 못한다(따라가지 않는·비차단 열기는 platform 몫 — 아직 없음).
pub(super) fn read_json(path: &Path, max: u64) -> Result<serde_json::Value, String> {
    let io = |e: io::Error| format!("read kind={:?} {e}", e.kind());
    let not_regular = || "not a regular file".to_owned();
    if !fs::symlink_metadata(path).map_err(io)?.is_file() {
        return Err(not_regular());
    }
    let file = File::open(path).map_err(io)?;
    if !file.metadata().map_err(io)?.is_file() {
        return Err(not_regular());
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() as u64 > max {
        return Err(format!("size over max={max}"));
    }
    serde_json::from_slice(&bytes).map_err(|e| json_reason("json", &e))
}

/// 링크는 따라가지 않고 링크 자체만 지운다(`remove_dir_all` 은 링크 안으로 들어가지 않음).
pub(super) fn remove_path(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// `rename` 을 PermissionDenied 일 때만 [`RENAME_TRIES`] 번까지 부른다. 성공 = 시도 횟수, 실패 = 같은 kind + 문구에 횟수.
pub(super) fn rename_retrying(
    from: &Path,
    to: &Path,
    mut rename: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> io::Result<u32> {
    let mut tries = 1;
    loop {
        match rename(from, to) {
            Ok(()) => return Ok(tries),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && tries < RENAME_TRIES => {
                tries += 1;
                thread::sleep(RENAME_RETRY_DELAY);
            }
            Err(e) => return Err(io::Error::new(e.kind(), format!("{e} tries={tries}"))),
        }
    }
}

/// 링크가 아닌 실제 폴더만 true(없음·읽기 실패·링크 = false).
pub(super) fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// 저장 ID 형식: 소문자 16 hex.
pub(super) fn is_valid_id(id: &str) -> bool {
    id.len() == ID_HEX_LEN && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// 손상 목록 로그 칸: 항목마다 200자, 20개까지 + "+N more".
pub(super) fn summarize(items: &[String]) -> String {
    let mut out: Vec<String> = items
        .iter()
        .take(LOGGED_ITEMS)
        .map(|s| s.chars().take(LOGGED_CHARS).collect())
        .collect();
    if items.len() > LOGGED_ITEMS {
        out.push(format!("+{} more", items.len() - LOGGED_ITEMS));
    }
    format!("{out:?}")
}
