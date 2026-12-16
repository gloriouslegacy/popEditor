// projects::read: 다른 모듈(export, F9)에 내주는 읽기 — 저장된 시안 열기와 자산 바이트 상한 읽기(s6-structure §2-2).
// 자산 읽기는 쓰지 않는다. 열기는 projects_open 과 같아 canvas 불일치 복구 때 design.json 을 다시 쓴다. 로그는 호출자 종단 한 줄(D6-1).
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use super::commands::check_design;
use super::store::{Opened, ProjectStore, DIR};
use super::store_fs::{broken, is_real_dir, is_valid_id};
use crate::error::{AppError, ErrorCode};
use crate::storage::{allowed_ext, AssetKey};

/// 프로젝트 폴더 안 자산 폴더(store.rs 배치와 같음).
const ASSETS_DIR: &str = "assets";

/// `projects_open` 과 같은 열기: 없거나 형식 밖 id = None, 손상 = E_FILE_BROKEN(fault),
/// canvas ≠ 프리셋 복사본이면 refit → `check_design` → design.json 다시 쓰기.
pub(crate) fn open_for_export(store: &ProjectStore, id: &str) -> Result<Option<Opened>, AppError> {
    store.open_and_repair(id, check_design)
}

/// 그 프로젝트 `assets/<key>` 바이트. 일반 파일만, limits `attachmentImageMaxBytes` 까지(첨부·로고 상한 중 큰 값).
/// id·키 형식 밖(png·jpg·svg 키만) · 프로젝트·자산 폴더가 링크 · 없음 · 링크 · 상한 초과 = E_FILE_BROKEN(fault).
#[cfg_attr(not(test), expect(dead_code, reason = "export 출력(F9)이 부른다"))]
pub(crate) fn asset(store: &ProjectStore, id: &str, key: &str) -> Result<Vec<u8>, AppError> {
    let parsed = AssetKey::parse(key).filter(|_| is_valid_id(id) && allowed_ext("project", key));
    let Some(key) = parsed else {
        let err = AppError::new(ErrorCode::FileBroken, &[("file", DIR)]);
        return Err(err.with_cause("asset id or key not in format").fault());
    };
    let dir = store.path(id).join(ASSETS_DIR);
    if !is_real_dir(&store.path(id)) || !is_real_dir(&dir) {
        return Err(broken(id, ASSETS_DIR, "asset folder not a real dir"));
    }
    let path = dir.join(key.as_str());
    let max = popeditor_core::limits::get().attachment_image_max_bytes as u64;
    read_bytes(&path, max)
        .map_err(|why| broken(id, &format!("{ASSETS_DIR}/{}", key.as_str()), &why))
}

/// 링크를 따르지 않고 일반 파일인지 확인 → 열기 → 다시 확인 → `max + 1` 바이트까지만 읽음. 실패 = Err(사유).
/// shortcut: store_fs::read_json 과 같은 확인 순서를 복제, 세 번째 바이트 읽기가 생기면 store_fs 로 합친다.
fn read_bytes(path: &Path, max: u64) -> Result<Vec<u8>, String> {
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
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use popeditor_core::{Design, ProjectMeta};

    use super::*;

    const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
    const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");

    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            if let Err(e) = fs::remove_dir_all(&self.0) {
                eprintln!("test dir cleanup failed {}: {e}", self.0.display());
            }
        }
    }

    /// 프로젝트 하나를 만든 저장소와 그 id, 자산 폴더.
    fn project(name: &str) -> (TempDir, ProjectStore, String, PathBuf) {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-project-read-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        let store = ProjectStore::new(&dir);
        let meta: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
        let design: Design = serde_json::from_str(DESIGN).unwrap();
        let id = store.create(meta, &design, &[], &[]).unwrap().id;
        let assets = store.path(&id).join(ASSETS_DIR);
        (TempDir(dir), store, id, assets)
    }

    fn file_broken(file: &str) -> AppError {
        AppError::new(ErrorCode::FileBroken, &[("file", file)])
    }

    #[test]
    fn open_for_export_reads_saved_design_and_missing_is_none() {
        let (_tmp, store, id, _) = project("open");
        let opened = open_for_export(&store, &id).unwrap().expect("found");
        let saved: Design = serde_json::from_str(DESIGN).unwrap();
        let json = |d: &Design| serde_json::to_value(d).unwrap();
        assert_eq!(json(&opened.design), json(&saved));
        assert!(open_for_export(&store, "ffffffffffffffff")
            .unwrap()
            .is_none());
        assert!(open_for_export(&store, "../x").unwrap().is_none());
    }

    #[test]
    fn asset_reads_bytes_up_to_limit_and_rejects_bad_input() {
        let (_tmp, store, id, assets) = project("asset");
        let key = format!("{}.png", "a".repeat(64));
        fs::write(assets.join(&key), b"PNG").unwrap();
        assert_eq!(asset(&store, &id, &key).unwrap(), b"PNG");
        let max = popeditor_core::limits::get().attachment_image_max_bytes;
        let big = format!("{}.jpg", "b".repeat(64));
        fs::write(assets.join(&big), vec![0u8; max]).unwrap();
        assert_eq!(asset(&store, &id, &big).unwrap().len(), max);
        fs::write(assets.join(&big), vec![0u8; max + 1]).unwrap();
        let rel = |k: &str| format!("projects/{id}/assets/{k}");
        assert_eq!(asset(&store, &id, &big), Err(file_broken(&rel(&big))));
        let missing = format!("{}.svg", "c".repeat(64));
        assert_eq!(
            asset(&store, &id, &missing),
            Err(file_broken(&rel(&missing)))
        );
        let font = format!("{}.ttf", "d".repeat(64));
        for (pid, k) in [
            (id.as_str(), "../project.json"),
            (&id, &font),
            ("../x", &key),
        ] {
            assert_eq!(asset(&store, pid, k), Err(file_broken("projects")), "{k}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn asset_does_not_follow_links() {
        let (_tmp, store, id, assets) = project("link");
        let key = format!("{}.png", "e".repeat(64));
        std::os::unix::fs::symlink(store.path(&id).join("project.json"), assets.join(&key))
            .unwrap();
        let file = format!("projects/{id}/assets/{key}");
        assert_eq!(asset(&store, &id, &key), Err(file_broken(&file)));
    }

    /// 자산 폴더가 밖을 가리키는 링크면 그 안의 일반 파일도 읽지 않는다.
    #[cfg(unix)]
    #[test]
    fn asset_folder_link_is_broken() {
        let (tmp, store, id, assets) = project("dir_link");
        let key = format!("{}.png", "f".repeat(64));
        let outside = tmp.0.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join(&key), b"PNG").unwrap();
        fs::remove_dir(&assets).unwrap();
        std::os::unix::fs::symlink(&outside, &assets).unwrap();
        let file = format!("projects/{id}/assets");
        assert_eq!(asset(&store, &id, &key), Err(file_broken(&file)));
    }
}
