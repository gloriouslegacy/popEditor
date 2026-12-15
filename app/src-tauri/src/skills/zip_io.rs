//! 스킬 zip: 가져오기는 메모리에서만 읽고(디스크에 풀지 않음) SKILL.md 하나만 풀며 세고,
//! 내보내기는 `<이름>/SKILL.md` 한 항목 stored zip 을 고정 시각으로 쓴다(F15).
//!
//! SKILL.md 찾기: 맨 위(`SKILL.md`) 또는 한 폴더 아래(`<폴더>/SKILL.md`)의 일반 파일, 이름은
//! 대소문자까지 같아야 한다. 그런 항목이 없거나 둘 이상이면 거부. 더 깊은 SKILL.md 는 버리는
//! 파일로 센다. 버리는 파일은 풀지 않으므로 풀린 합계 = SKILL.md 하나(본문 + 앞머리 상한).

use std::io::{Cursor, Read, Write};

use zip::read::ZipFileEntry;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::error::{AppError, ErrorCode};

const SKILL_FILE: &str = "SKILL.md";
/// 오류 params 의 `file` 은 사용자 값이 아닌 고정 글자만(F14).
const ZIP_FILE: &str = "zip";
const MIB: f64 = 1_048_576.0;
const EOCD_SIG: &[u8] = b"PK\x05\x06";
const ZIP64_LOCATOR_SIG: &[u8] = b"PK\x06\x07";
const ZIP64_LOCATOR_LEN: usize = 20;
const EOCD_LEN: usize = 22;
/// zip 크레이트가 EOCD 를 찾는 범위(구조체 크기 + 서명 4 + 설명 64KiB)를 넉넉히 덮는다.
/// 크레이트는 뒤 후보가 맞지 않으면 앞 후보로 되돌아가므로 이 안의 후보를 모두 검사한다.
const EOCD_WINDOW: usize = 128 + 4 + (1 << 16);

#[derive(Debug, PartialEq)]
pub(crate) struct ZipFound {
    pub(crate) skill_md: Vec<u8>,
    /// SKILL.md 밖 파일 수(폴더 항목은 세지 않음) — `I_SKILL_SKIPPED_FILES` 의 n.
    pub(crate) skipped: usize,
}

pub(crate) fn read_zip(bytes: &[u8]) -> Result<ZipFound, AppError> {
    let limits = popeditor_core::limits::get();
    if bytes.len() > limits.skill_zip_max_bytes {
        return Err(size_error(ZIP_FILE, limits.skill_zip_max_bytes).with_cause("zip bytes"));
    }
    check_eocd(bytes, limits.skill_zip_max_entries)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| broken(ZIP_FILE, format_args!("zip open: {e}")))?;
    if archive.has_duplicate_names() {
        return Err(broken(ZIP_FILE, "zip duplicate names"));
    }
    if archive.len() > limits.skill_zip_max_entries {
        return Err(too_many(limits.skill_zip_max_entries, archive.len()));
    }
    let mut found = None;
    let mut files = 0usize;
    for index in 0..archive.len() {
        let entry = archive
            .by_index_data(index)
            .map_err(|e| broken(ZIP_FILE, format_args!("zip entry {index}: {e}")))?;
        check_entry(&entry, index)?;
        if entry.is_dir() {
            continue;
        }
        files += 1;
        if is_skill_md(entry.name_raw()) && found.replace(index).is_some() {
            return Err(broken(SKILL_FILE, "zip has more than one SKILL.md"));
        }
    }
    let index = found.ok_or_else(|| broken(SKILL_FILE, "zip has no SKILL.md"))?;
    let skill_md = inflate(&mut archive, index)?;
    Ok(ZipFound {
        skill_md,
        skipped: files.saturating_sub(1),
    })
}

/// `<name>/SKILL.md` 한 항목, stored, 1980-01-01 고정 시각 — 같은 입력이면 같은 바이트.
pub(crate) fn write_zip(name: &str, skill_md: &[u8]) -> Result<Vec<u8>, AppError> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file(format!("{name}/{SKILL_FILE}"), options)
        .and_then(|()| writer.write_all(skill_md).map_err(Into::into))
        .and_then(|()| writer.finish())
        .map(Cursor::into_inner)
        .map_err(|e| {
            AppError::new(ErrorCode::Ipc, &[("cmd", "skills_export")])
                .with_cause(format_args!("zip write: {e}"))
        })
}

/// 파서가 항목 표를 만들기 전에 EOCD 의 전체 항목 수를 센다. zip64 는 항목 수가 u16 을
/// 넘을 수 있어 표지(항목 수 0xFFFF·크기/위치 0xFFFFFFFF·zip64 locator)만 보여도 거부.
fn check_eocd(bytes: &[u8], max_entries: usize) -> Result<(), AppError> {
    let candidates = bytes
        .windows(EOCD_LEN)
        .enumerate()
        .skip(bytes.len().saturating_sub(EOCD_WINDOW))
        .filter(|(_, w)| w.starts_with(EOCD_SIG))
        .filter_map(|(at, w)| Some((at, <[u8; EOCD_LEN]>::try_from(w).ok()?)));
    let mut seen = false;
    for (at, rec) in candidates {
        seen = true;
        let [_, _, _, _, _, _, _, _, d0, d1, n0, n1, s0, s1, s2, s3, o0, o1, o2, o3, _, _] = rec;
        let total = u16::from_le_bytes([n0, n1]);
        let locator = at
            .checked_sub(ZIP64_LOCATOR_LEN)
            .and_then(|l| bytes.get(l..))
            .is_some_and(|b| b.starts_with(ZIP64_LOCATOR_SIG));
        if locator
            || [u16::from_le_bytes([d0, d1]), total].contains(&u16::MAX)
            || [[s0, s1, s2, s3], [o0, o1, o2, o3]].contains(&u32::MAX.to_le_bytes())
        {
            return Err(broken(ZIP_FILE, format_args!("zip eocd at {at}: zip64")));
        }
        if usize::from(total) > max_entries {
            return Err(too_many(max_entries, usize::from(total)));
        }
    }
    if !seen {
        return Err(broken(ZIP_FILE, "zip eocd missing"));
    }
    Ok(())
}

fn too_many(max_entries: usize, total: usize) -> AppError {
    let n = max_entries.to_string();
    AppError::new(ErrorCode::TooMany, &[("field", "entries"), ("n", &n)])
        .with_cause(format_args!("zip entries={total}"))
}

fn check_entry(entry: &ZipFileEntry<'_>, index: usize) -> Result<(), AppError> {
    let reason = if !safe_name(entry.name_raw()) {
        "unsafe path"
    } else if entry.is_symlink() {
        "symlink"
    } else if entry.encrypted() {
        "encrypted"
    } else if !matches!(
        entry.compression(),
        CompressionMethod::Stored | CompressionMethod::Deflated
    ) {
        "compression method"
    } else {
        return Ok(());
    };
    Err(broken(
        ZIP_FILE,
        format_args!("zip entry {index}: {reason}"),
    ))
}

/// 위로 나가는 경로(`..` 조각)·절대 경로·`\`·드라이브 문자(`:` 전부)·NUL·빈 이름 거부.
fn safe_name(name: &[u8]) -> bool {
    !name.is_empty()
        && !name.starts_with(b"/")
        && !name.iter().any(|b| matches!(b, 0 | b'\\' | b':'))
        && !name.split(|b| *b == b'/').any(|part| part == b"..")
}

fn is_skill_md(name: &[u8]) -> bool {
    let parts: Vec<&[u8]> = name.split(|b| *b == b'/').collect();
    matches!(parts.as_slice(), [file] | [_, file] if *file == SKILL_FILE.as_bytes())
}

/// 헤더의 풀린 크기를 믿지 않고 상한 + 1 바이트까지만 풀어 센다(zip 폭탄).
fn inflate(archive: &mut ZipArchive<Cursor<&[u8]>>, index: usize) -> Result<Vec<u8>, AppError> {
    let limits = popeditor_core::limits::get();
    let cap = limits.skill_body_max_bytes + limits.skill_frontmatter_max_bytes;
    let file = archive
        .by_index(index)
        .map_err(|e| broken(SKILL_FILE, format_args!("zip SKILL.md open: {e}")))?;
    let mut out = Vec::new();
    file.take(cap as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|e| broken(SKILL_FILE, format_args!("zip SKILL.md inflate: {e}")))?;
    if out.len() > cap {
        return Err(size_error(SKILL_FILE, cap).with_cause("zip SKILL.md inflated past limit"));
    }
    Ok(out)
}

fn broken(file: &str, cause: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::FileBroken, &[("file", file)]).with_cause(cause)
}

fn size_error(file: &str, max: usize) -> AppError {
    let limit = (max as f64 / MIB).to_string();
    AppError::new(ErrorCode::FileSize, &[("file", file), ("limit", &limit)])
}

#[cfg(test)]
#[path = "zip_io_tests.rs"]
mod tests;
