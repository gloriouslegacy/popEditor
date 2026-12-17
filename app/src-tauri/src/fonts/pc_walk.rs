//! fonts::pc 의 폴더 훑기: 읽을 폴더 안 폰트 파일 경로를 모은다(깊이·파일 수·항목 수·폴더 수·시간 상한).

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use popeditor_core::limits::Limits;

use super::{Run, Tally};

const EXTENSIONS: [&str; 3] = ["ttf", "otf", "ttc"];

/// 읽을 폴더(실제 경로) 안의 ttf·otf·ttc 실제 경로, 폴더마다 이름순. 폴더 링크는 따라가지 않는다 — 가리키는 곳이
/// 읽는 폴더 안이면 어차피 훑고, 밖이면 넣지 않으므로. 파일 링크는 실제 경로가 읽는 폴더 안일 때만, 같은 실제 경로는 한 번.
/// 상한에 걸리면 그 자리에서 멈추고 그때까지 모은 경로를 돌려준다.
pub(super) fn walk(dirs: &[PathBuf], limits: &Limits, run: &mut Run) -> Vec<PathBuf> {
    let roots = roots(dirs, &mut run.tally);
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    let mut counts = Counts::default();
    let mut stack: Vec<(PathBuf, usize)> = roots.iter().rev().map(|r| (r.clone(), 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        if run.out_of_time() {
            return files;
        }
        let Some(entries) = entries(&dir, &mut counts, run) else {
            return files;
        };
        let mut subdirs = Vec::new();
        for entry in entries {
            let Ok(kind) = entry.file_type() else {
                run.tally.add("unreadable");
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                if depth < limits.pc_font_dir_depth_max {
                    subdirs.push((path, depth + 1));
                } else {
                    run.tally.add("too_deep");
                }
                continue;
            }
            if !has_font_ext(&path) {
                continue;
            }
            let Some(real) = real_path(path, kind.is_symlink(), &roots) else {
                run.tally.add("link_outside");
                continue;
            };
            if !seen.insert(real.clone()) {
                run.tally.add("same_file");
                continue;
            }
            if files.len() >= limits.pc_font_files_max {
                run.tally.add("files_cap");
                return files;
            }
            files.push(real);
        }
        stack.extend(subdirs.into_iter().rev());
    }
    files
}

/// 한 번 훑기에서 읽은 폴더 수·read_dir 로 본 항목 수.
#[derive(Default)]
struct Counts {
    dirs: usize,
    entries: usize,
}

/// 폴더 하나의 항목(이름순). 폴더 수·항목 총수 상한을 넘으면 `entries_cap` 을 세고 None(멈춤) — 항목은 Vec 에
/// 모으기 전에 하나씩 센다. 못 읽는 폴더·항목은 건너뛴다.
fn entries(dir: &Path, counts: &mut Counts, run: &mut Run) -> Option<Vec<fs::DirEntry>> {
    counts.dirs += 1;
    if counts.dirs > run.caps.dirs {
        run.tally.add("entries_cap");
        return None;
    }
    let Ok(read) = fs::read_dir(dir) else {
        run.tally.add("dir_unreadable");
        return Some(Vec::new());
    };
    let mut entries = Vec::new();
    for entry in read {
        counts.entries += 1;
        if counts.entries > run.caps.entries {
            run.tally.add("entries_cap");
            return None;
        }
        match entry {
            Ok(e) => entries.push(e),
            Err(_) => run.tally.add("unreadable"),
        }
    }
    entries.sort_by_key(fs::DirEntry::file_name);
    Some(entries)
}

/// 읽을 폴더의 실제 경로(같은 곳은 한 번). 없는 폴더는 흔하니 못 읽음과 따로 센다.
fn roots(dirs: &[PathBuf], tally: &mut Tally) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        match fs::canonicalize(dir) {
            Ok(real) if !roots.contains(&real) => roots.push(real),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => tally.add("dir_missing"),
            Err(_) => tally.add("dir_unreadable"),
        }
    }
    roots
}

/// 링크가 아니면 그대로(폴더 링크를 따라가지 않으니 이미 실제 경로). 링크는 실제 경로가 읽는 폴더 중 하나 안일
/// 때만 그 경로, 끊긴 링크·바깥은 None.
fn real_path(path: PathBuf, is_link: bool, roots: &[PathBuf]) -> Option<PathBuf> {
    if !is_link {
        return Some(path);
    }
    fs::canonicalize(path)
        .ok()
        .filter(|p| roots.iter().any(|r| p.starts_with(r)))
}

fn has_font_ext(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}
