// storage: 데이터 폴더 배치·생성·원자적 쓰기·meta.json(baseline D5). 파일 쓰기는 모두 write_atomic 을 거친다.
mod assets;
pub(crate) mod id;
#[cfg_attr(not(test), expect(dead_code, reason = "export 출력 쓰기(F9)가 부른다"))]
mod new_file;
pub(crate) mod tmp;

pub(crate) use assets::{
    allowed_ext, asset_response, put_asset, read_asset, resolve, split_uri, AssetKey,
};
#[expect(unused_imports, reason = "export 출력 쓰기(F9)가 부른다")]
pub(crate) use new_file::write_new;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tauri::{AppHandle, Manager, Runtime};

use crate::error::{AppError, ErrorCode};

const META_FILE: &str = "meta.json";
/// 데이터 폴더 형식 표지. **되돌리기 어려움(저장 데이터 형식)** — 바꾸는 순서는 baseline D5.
const META_JSON: &[u8] = br#"{"formatVersion":1}"#;

/// 앱 데이터 폴더(`%APPDATA%\<식별자>`, `dir_override` 가 있으면 그 경로)를 정하고 보장한 뒤 경로를 돌려준다.
pub(crate) fn init<R: Runtime>(
    app: &AppHandle<R>,
    dir_override: Option<PathBuf>,
) -> Result<PathBuf, AppError> {
    let dir = match dir_override {
        Some(dir) => dir,
        None => app.path().app_data_dir().map_err(|e| {
            let id = &app.config().identifier;
            data_dir_error(Path::new(id))
                .with_cause(format_args!("data dir resolve identifier={id} err={e}"))
        })?,
    };
    ensure_data_dir(&dir)?;
    Ok(dir)
}

/// 폴더를 만들고 `meta.json` 이 없으면 원자적으로 쓴다. 이미 있으면 그대로 둔다. 실패 = E_DATA_DIR(params path).
fn ensure_data_dir(dir: &Path) -> Result<(), AppError> {
    let meta = dir.join(META_FILE);
    let result = fs::create_dir_all(dir).and_then(|()| {
        if meta.try_exists()? {
            return Ok(());
        }
        write_atomic(&meta, META_JSON)
    });
    match result {
        Ok(()) => {
            log::debug!(target: "storage", "data dir ready path={}", dir.display());
            Ok(())
        }
        Err(e) => Err(data_dir_error(dir)
            .with_cause(format_args!("data dir create kind={:?} err={e}", e.kind()))),
    }
}

fn data_dir_error(dir: &Path) -> AppError {
    AppError::new(ErrorCode::DataDir, &[("path", &dir.display().to_string())])
}

/// 프로세스 안 tmp 이름 구분용 카운터.
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// `<파일>.<pid>-<카운터>.tmp` 를 새로 만들어 쓰고 디스크에 내린 뒤 rename 으로 바꾼다.
/// 동시 쓰기끼리 tmp 가 겹치지 않는다. 실패하면 원본은 그대로이고 남은 tmp 는 지운다.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}-{seq}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let result = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, path));
    if result.is_err() && tmp.is_file() {
        if let Err(e) = fs::remove_file(&tmp) {
            log::warn!(target: "storage", "tmp cleanup failed path={} err={e}", tmp.display());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 테스트마다 다른 임시 폴더. 끝나면 지운다(assets 테스트도 쓴다).
    pub(super) struct TempDir(pub(super) PathBuf);

    impl TempDir {
        pub(super) fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("popeditor-test-{}-{name}", std::process::id()));
            if dir.exists() {
                fs::remove_dir_all(&dir).expect("clear stale test dir");
            }
            fs::create_dir_all(&dir).expect("create test dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            if let Err(e) = fs::remove_dir_all(&self.0) {
                eprintln!("test dir cleanup failed {}: {e}", self.0.display());
            }
        }
    }

    /// 폴더에 남은 `.tmp` 파일 이름들(assets 테스트도 쓴다).
    pub(super) fn tmp_leftovers(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .expect("read test dir")
            .map(|e| e.expect("dir entry").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tmp"))
            .collect()
    }

    #[test]
    fn creates_new_data_dir_with_meta() {
        let tmp = TempDir::new("new");
        let dir = tmp.0.join("a").join("io.example");
        ensure_data_dir(&dir).expect("data dir created");
        assert_eq!(fs::read(dir.join(META_FILE)).unwrap(), META_JSON);
        assert!(tmp_leftovers(&dir).is_empty());
    }

    #[test]
    fn keeps_existing_meta() {
        let tmp = TempDir::new("keep");
        let existing = br#"{"formatVersion":1,"note":"old"}"#;
        fs::write(tmp.0.join(META_FILE), existing).unwrap();
        ensure_data_dir(&tmp.0).expect("existing data dir ok");
        assert_eq!(fs::read(tmp.0.join(META_FILE)).unwrap(), existing);
    }

    /// T1.2: 데이터 폴더 자리에 파일이 있어 만들 수 없으면 E_DATA_DIR(path = 그 경로).
    #[test]
    fn file_in_place_of_dir_is_e_data_dir() {
        let tmp = TempDir::new("blocked");
        let dir = tmp.0.join("popEditor");
        fs::write(&dir, b"not a dir").unwrap();
        let err = ensure_data_dir(&dir).expect_err("must fail");
        let path = dir.display().to_string();
        assert_eq!(err, AppError::new(ErrorCode::DataDir, &[("path", &path)]));
        assert!(err
            .cause()
            .is_some_and(|c| c.starts_with("data dir create kind=")));
        assert_eq!(
            err.to_string(),
            format!("E_DATA_DIR: {path}를 만들 수 없습니다")
        );
    }

    #[test]
    fn atomic_write_replaces_content() {
        let tmp = TempDir::new("replace");
        let file = tmp.0.join("a.json");
        fs::write(&file, b"old").unwrap();
        write_atomic(&file, b"new").expect("write ok");
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert!(tmp_leftovers(&tmp.0).is_empty());
    }

    #[test]
    fn atomic_write_failure_keeps_original_and_cleans_tmp() {
        let tmp = TempDir::new("fail");
        // 대상 자리에 비어 있지 않은 폴더를 두어 rename 단계에서 실패시킨다.
        let target = tmp.0.join("a.json");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("old"), b"old").unwrap();
        write_atomic(&target, b"new").expect_err("must fail");
        assert_eq!(fs::read(target.join("old")).unwrap(), b"old");
        assert!(tmp_leftovers(&tmp.0).is_empty());
    }
}
