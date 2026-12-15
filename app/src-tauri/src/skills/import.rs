// skills::import: 가져오기 공통 흐름(F15 '추가 네 경로', s56-structure §1-2 ImportOutcome).
// 폴더·붙여넣기·zip 결과에서 SKILL.md 바이트를 얻어 split → read → 고쳐 받기 → 검사 → 같은 이름이면 묻고(무상태) 아니면 저장한다.
// 오류 params·로그에는 고정 글·숫자만 싣는다(경로·이름·본문 없음, F14).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use popeditor_core::limits;

use super::frontmatter::{join, read, split, write, FrontError};
use super::rules;
use super::store::{Skill, SkillStore};
use super::zip_io::ZipFound;
use crate::error::{AppError, ErrorCode};

const SKILL_FILE: &str = "SKILL.md";
const MIB: f64 = 1_048_576.0;

#[derive(Debug, PartialEq)]
pub(crate) enum Imported {
    Saved(Skill),
    /// 같은 이름의 내 스킬이 있어 저장하지 않음. `text` = 고쳐 받기를 마친 SKILL.md 전문(확인 뒤 `import_text` 로 다시 보냄).
    Exists {
        text: String,
    },
}

#[derive(Debug, PartialEq)]
pub(crate) struct ImportOutcome {
    pub(crate) imported: Imported,
    /// 고친 뒤 이름 — `I_SKILL_SAME_NAME` 의 name.
    pub(crate) name: String,
    /// 가져오지 않은 파일 수 — `I_SKILL_SKIPPED_FILES` 의 n.
    pub(crate) skipped: usize,
    /// 고쳐 받은 칸이 있음 — `I_SKILL_FIXED`.
    pub(crate) fixed: bool,
}

/// 고른 폴더에서 SKILL.md(맨 위 또는 한 폴더 아래, 하나만)를 찾아 가져온다. 나머지 파일은 세기만 한다.
pub(crate) fn import_folder(
    store: &SkillStore,
    folder: &Path,
    overwrite: bool,
) -> Result<ImportOutcome, AppError> {
    let (file, skipped) = scan_folder(folder)?;
    let bytes = read_capped(&file)?;
    import_bytes(store, &bytes, skipped, overwrite, "folder")
}

/// 붙여넣은 글(UTF-8 바이트). 붙여넣기 상한을 먼저 본다.
pub(crate) fn import_text(
    store: &SkillStore,
    bytes: &[u8],
    overwrite: bool,
) -> Result<ImportOutcome, AppError> {
    let max = limits::get().skill_paste_max_bytes;
    if bytes.len() > max {
        return Err(size_error(max).with_cause(format_args!("paste bytes={}", bytes.len())));
    }
    import_bytes(store, bytes, 0, overwrite, "text")
}

/// `zip_io::read_zip` 결과.
pub(crate) fn import_zip(
    store: &SkillStore,
    found: ZipFound,
    overwrite: bool,
) -> Result<ImportOutcome, AppError> {
    import_bytes(store, &found.skill_md, found.skipped, overwrite, "zip")
}

fn import_bytes(
    store: &SkillStore,
    bytes: &[u8],
    skipped: usize,
    overwrite: bool,
    source: &str,
) -> Result<ImportOutcome, AppError> {
    let (front, body) = split(bytes).map_err(front_error)?;
    let (meta, fixed) = rules::fix_on_import(read(&front).map_err(front_error)?);
    rules::check(&meta, body)?;
    let written = write(&front, &meta).map_err(front_error)?;
    // 고친 칸이 앞머리를 상한 너머로 늘리면 같은 이름 확인을 묻기 전에 거부한다(다시 보내도 `split` 이 거부함).
    if written.len() > limits::get().skill_frontmatter_max_bytes {
        return Err(front_error(FrontError::TooLarge));
    }
    // 읽을 때 잘린 긴 제목은 Meta 로는 안 보이고 다시 쓴 앞머리에서만 드러난다.
    let fixed = fixed || written != front;
    let front = written;
    let name = meta.name.clone();
    let imported = if !overwrite && store.exists(&name)? {
        Imported::Exists {
            text: join(&front, body),
        }
    } else {
        Imported::Saved(store.save_imported(&front, meta, body, overwrite)?)
    };
    let saved = matches!(imported, Imported::Saved(_));
    log::info!(target: "skills", "skill import source={source} saved={saved} skipped={skipped} fixed={fixed}");
    Ok(ImportOutcome {
        imported,
        name,
        skipped,
        fixed,
    })
}

/// 링크를 따라가지 않고 훑는다(폴더 링크는 들어가지 않고 파일 하나로 셈). 항목 수 상한을 넘으면 E_TOO_MANY.
/// 맨 위·한 폴더 아래의 `SKILL.md`(대소문자까지 같음)가 링크·보통 파일 아님이거나, 없거나 둘 이상이면 E_FILE_BROKEN.
fn scan_folder(root: &Path) -> Result<(PathBuf, usize), AppError> {
    let max = limits::get().skill_folder_scan_max_entries;
    let mut dirs = vec![(root.to_path_buf(), 0usize)];
    let (mut seen, mut files) = (0usize, 0usize);
    let mut found = None;
    while let Some((dir, depth)) = dirs.pop() {
        let entries = fs::read_dir(&dir).map_err(|e| io_broken("read dir", &e))?;
        for entry in entries {
            let entry = entry.map_err(|e| io_broken("dir entry", &e))?;
            seen += 1;
            if seen > max {
                let n = max.to_string();
                return Err(
                    AppError::new(ErrorCode::TooMany, &[("field", "entries"), ("n", &n)])
                        .with_cause("folder entries over limit"),
                );
            }
            let kind = entry.file_type().map_err(|e| io_broken("file type", &e))?;
            if depth <= 1 && entry.file_name() == SKILL_FILE {
                if !kind.is_file() {
                    return Err(broken("folder SKILL.md not a regular file"));
                }
                if found.replace(entry.path()).is_some() {
                    return Err(broken("folder has more than one SKILL.md"));
                }
            }
            if kind.is_dir() {
                dirs.push((entry.path(), depth + 1));
            } else {
                files += 1;
            }
        }
    }
    let file = found.ok_or_else(|| broken("folder has no SKILL.md"))?;
    Ok((file, files.saturating_sub(1)))
}

/// 크기를 먼저 보고 본문 + 앞머리 상한 + 1 바이트까지만 읽는다.
fn read_capped(file: &Path) -> Result<Vec<u8>, AppError> {
    let l = limits::get();
    let cap = l.skill_body_max_bytes + l.skill_frontmatter_max_bytes;
    let len = fs::symlink_metadata(file)
        .map_err(|e| io_broken("stat", &e))?
        .len();
    let mut bytes = Vec::new();
    if len <= cap as u64 {
        fs::File::open(file)
            .and_then(|f| f.take(cap as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| io_broken("read", &e))?;
    }
    if len > cap as u64 || bytes.len() > cap {
        return Err(size_error(cap).with_cause("folder SKILL.md over limit"));
    }
    Ok(bytes)
}

fn front_error(e: FrontError) -> AppError {
    match e {
        FrontError::TooLarge => {
            let l = limits::get();
            size_error(l.skill_body_max_bytes + l.skill_frontmatter_max_bytes)
                .with_cause("front too large")
        }
        e => broken(format_args!("front {e:?}")),
    }
}

fn broken(cause: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::FileBroken, &[("file", SKILL_FILE)]).with_cause(cause)
}

fn io_broken(step: &str, e: &std::io::Error) -> AppError {
    broken(format_args!("folder {step} kind={:?}", e.kind()))
}

fn size_error(max: usize) -> AppError {
    let limit = (max as f64 / MIB).to_string();
    AppError::new(
        ErrorCode::FileSize,
        &[("file", SKILL_FILE), ("limit", &limit)],
    )
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
