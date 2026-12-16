// 데이터 폴더 밖(출력 폴더)에 새 파일을 덮어쓰지 않고 원자적으로 만든다(s6-structure §7).
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Component, Path};
use std::sync::atomic::Ordering;

use super::TMP_SEQ;

/// `dir/name` 자리를 `create_new` 로 먼저 잡고(같은 이름 파일·링크가 있으면 `AlreadyExists`),
/// 같은 폴더 임시 파일에 `write` 로 흘려 쓴 뒤 fsync 하고 그 자리로 rename 한다. 돌려주는 값은 파일 크기.
/// 실패하면 임시 파일을 지우고, 잡은 자리는 아직 0바이트 일반 파일일 때만 지운다.
/// 이름이 경로 한 칸이 아니면(`/`·`..` 등) `InvalidInput`. `AlreadyExists` 는 최종 이름이 이미 있을 때만.
/// 자리 잡기는 같은 프로세스 안 경합만 막는다(자리와 rename 사이 다른 프로세스가 바꿔 끼우면 교체될 수 있음 — 받아들임).
/// 로그에는 출력 경로·이름을 남기지 않는다.
pub(crate) fn write_new(
    dir: &Path,
    name: &str,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<u64> {
    let mut parts = Path::new(name).components();
    if !matches!((parts.next(), parts.next()), (Some(Component::Normal(n)), None) if n == name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "file name must be one path component",
        ));
    }
    let path = dir.join(name);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".popeditor-tmp-{}-{seq}.tmp", std::process::id()));
    let result = open_tmp(&tmp).and_then(|f| {
        fill(f, write)
            .and_then(|size| fs::rename(&tmp, &path).map(|()| size))
            .inspect_err(|_| remove(&tmp, "tmp"))
    });
    if result.is_err() {
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() && m.len() == 0 => remove(&path, "placeholder"),
            other => log::warn!(target: "storage",
                "new file placeholder changed, kept state={:?}", other.map(|m| m.file_type())),
        }
    }
    result
}

/// 임시 이름 충돌은 최종 이름 충돌(`AlreadyExists`)과 구별되게 `Other` 로 바꾼다.
fn open_tmp(tmp: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(tmp)
        .map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => io::Error::other(e),
            _ => e,
        })
}

fn fill(file: File, write: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<u64> {
    let mut out = BufWriter::new(file);
    write(&mut out)?;
    let file = out.into_inner().map_err(io::IntoInnerError::into_error)?;
    file.sync_all()?;
    Ok(file.metadata()?.len())
}

fn remove(path: &Path, what: &str) {
    if let Err(e) = fs::remove_file(path) {
        log::warn!(target: "storage", "new file cleanup failed what={what} err={e}");
    }
}

#[cfg(test)]
#[path = "new_file_tests.rs"]
mod tests;
