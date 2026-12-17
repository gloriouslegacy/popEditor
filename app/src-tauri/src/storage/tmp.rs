// storage::tmp: 첨부 임시 영역 `tmp/` 경로·비우기·키 하나 지우기·자산 복사(명세 F5·F10, s4 §6). 비우기 호출(시작·종료·화면 이탈)은 boot·assets 가 붙인다.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::assets::AssetKey;
use super::write_atomic;
use crate::error::{AppError, ErrorCode};

const TMP_DIR: &str = "tmp";

/// popasset `tmp` 영역의 자산 폴더(`<데이터>/tmp/assets/`, resolve 와 같은 배치).
pub(crate) fn tmp_assets_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(TMP_DIR).join("assets")
}

/// `<데이터>/tmp` 를 통째로 지운다(없으면 성공). 링크는 따라가지 않고 링크 자체만 지운다
/// (`remove_dir_all` 은 링크·Windows 정션 안으로 들어가지 않음). 실패 = E_SAVE(path `tmp`).
pub(crate) fn clear_tmp(data_dir: &Path) -> Result<(), AppError> {
    let dir = data_dir.join(TMP_DIR);
    let result = match fs::symlink_metadata(&dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(m) if m.is_file() => fs::remove_file(&dir),
        Ok(_) => fs::remove_dir_all(&dir),
    };
    result.map_err(|e| {
        AppError::new(ErrorCode::Save, &[("path", TMP_DIR)])
            .with_cause(format_args!("tmp clear kind={:?} err={e}", e.kind()))
    })?;
    log::debug!(target: "storage", "tmp cleared path={}", dir.display());
    Ok(())
}

/// `<데이터>/tmp/assets/<키>` 하나를 지운다(없으면 성공). 일반 파일만 — 링크면 링크 자체만, 폴더는 실패.
/// 실패 = E_SAVE(path `tmp/assets/<키>`).
pub(crate) fn remove_tmp_asset(data_dir: &Path, key: &AssetKey) -> Result<(), AppError> {
    let path = tmp_assets_dir(data_dir).join(key.as_str());
    let result = match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(m) if m.is_dir() => Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file")),
        Ok(_) => fs::remove_file(&path),
    };
    result.map_err(|e| {
        let rel = format!("{TMP_DIR}/assets/{}", key.as_str());
        AppError::new(ErrorCode::Save, &[("path", &rel)])
            .with_cause(format_args!("tmp asset remove kind={:?} err={e}", e.kind()))
    })
}

/// `from_dir/<키>` 를 `to_dir/<키>` 로 원자적으로 복사한다. 원본은 일반 파일만(링크·폴더·없음 = 실패),
/// 같은 키가 이미 있으면 쓰지 않는다(내용 주소). 실패 = E_SAVE(path `<to 폴더 이름>/<키>`).
pub(crate) fn copy_asset(from_dir: &Path, to_dir: &Path, key: &AssetKey) -> Result<(), AppError> {
    let (from, to) = (from_dir.join(key.as_str()), to_dir.join(key.as_str()));
    // shortcut: 검사와 읽기 사이에 원본이 링크로 바뀌는 경쟁은 막지 않음(read_asset 과 같음), 데이터 폴더에 외부 쓰기 주체가 생기면 다시 본다.
    let result = fs::symlink_metadata(&from).and_then(|m| {
        if !m.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "source is not a regular file",
            ));
        }
        if to.try_exists()? {
            return Ok(false);
        }
        fs::create_dir_all(to_dir)?;
        write_atomic(&to, &fs::read(&from)?).map(|()| true)
    });
    let written = result.map_err(|e| {
        let folder = to_dir.file_name().unwrap_or_default().to_string_lossy();
        let rel = format!("{folder}/{}", key.as_str());
        AppError::new(ErrorCode::Save, &[("path", &rel)])
            .with_cause(format_args!("asset copy kind={:?} err={e}", e.kind()))
    })?;
    log::debug!(target: "storage", "asset copied key={} written={written}", &key.as_str()[..12]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::resolve;
    use crate::storage::tests::{tmp_leftovers, TempDir};

    fn key(c: char) -> AssetKey {
        AssetKey::parse(&format!("{}.png", c.to_string().repeat(64))).expect("valid key")
    }

    #[test]
    fn tmp_assets_dir_matches_popasset_tmp_area() {
        let data = Path::new("data");
        let k = key('a');
        let expected = tmp_assets_dir(data).join(k.as_str());
        assert_eq!(resolve(data, "tmp", k.as_str()), Some(expected));
    }

    #[test]
    fn clear_tmp_removes_only_tmp_and_missing_is_ok() {
        let tmp = TempDir::new("tmp-clear");
        clear_tmp(&tmp.0).expect("missing tmp ok");
        let assets = tmp_assets_dir(&tmp.0);
        fs::create_dir_all(assets.join("sub")).unwrap();
        fs::write(assets.join("sub").join("x"), b"x").unwrap();
        fs::write(tmp.0.join(TMP_DIR).join("y"), b"y").unwrap();
        fs::write(tmp.0.join("keep.json"), b"k").unwrap();
        clear_tmp(&tmp.0).expect("clear ok");
        assert!(!tmp.0.join(TMP_DIR).exists());
        assert_eq!(fs::read(tmp.0.join("keep.json")).unwrap(), b"k");
    }

    #[cfg(unix)]
    #[test]
    fn clear_tmp_does_not_follow_symlinks() {
        let tmp = TempDir::new("tmp-link");
        let outside = tmp.0.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("x"), b"x").unwrap();
        fs::create_dir(tmp.0.join(TMP_DIR)).unwrap();
        std::os::unix::fs::symlink(&outside, tmp.0.join(TMP_DIR).join("link")).unwrap();
        clear_tmp(&tmp.0).expect("clear ok");
        assert_eq!(fs::read(outside.join("x")).unwrap(), b"x");
        // tmp 자체가 링크여도 링크만 지운다.
        let data = tmp.0.join("data");
        fs::create_dir(&data).unwrap();
        std::os::unix::fs::symlink(&outside, data.join(TMP_DIR)).unwrap();
        clear_tmp(&data).expect("clear link ok");
        assert!(fs::symlink_metadata(data.join(TMP_DIR)).is_err());
        assert_eq!(fs::read(outside.join("x")).unwrap(), b"x");
    }

    #[cfg(unix)]
    #[test]
    fn clear_tmp_failure_is_e_save_error_with_cause() {
        let tmp = TempDir::new("tmp-clear-fail");
        let not_dir = tmp.0.join("file");
        fs::write(&not_dir, b"x").unwrap();
        let err = clear_tmp(&not_dir).expect_err("data dir is a file");
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", TMP_DIR)]));
        assert_eq!(err.level(), log::Level::Error);
        assert!(err.cause().unwrap().starts_with("tmp clear kind="));
    }

    #[test]
    fn remove_tmp_asset_removes_file_missing_is_ok_dir_fails() {
        let tmp = TempDir::new("tmp-remove");
        let dir = tmp_assets_dir(&tmp.0);
        fs::create_dir_all(&dir).unwrap();
        let (a, b) = (key('a'), key('b'));
        fs::write(dir.join(a.as_str()), b"a").unwrap();
        remove_tmp_asset(&tmp.0, &a).expect("remove ok");
        assert!(!dir.join(a.as_str()).exists());
        remove_tmp_asset(&tmp.0, &a).expect("missing ok");
        fs::create_dir(dir.join(b.as_str())).unwrap();
        let err = remove_tmp_asset(&tmp.0, &b).expect_err("dir refused");
        let rel = format!("tmp/assets/{}", b.as_str());
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", &rel)]));
        assert!(dir.join(b.as_str()).is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn remove_tmp_asset_removes_only_the_link() {
        let tmp = TempDir::new("tmp-remove-link");
        let dir = tmp_assets_dir(&tmp.0);
        fs::create_dir_all(&dir).unwrap();
        fs::write(tmp.0.join("outside"), b"o").unwrap();
        let k = key('c');
        std::os::unix::fs::symlink(tmp.0.join("outside"), dir.join(k.as_str())).unwrap();
        remove_tmp_asset(&tmp.0, &k).expect("link removed");
        assert!(fs::symlink_metadata(dir.join(k.as_str())).is_err());
        assert_eq!(fs::read(tmp.0.join("outside")).unwrap(), b"o");
    }

    #[test]
    fn copy_asset_copies_atomically_and_keeps_existing() {
        let tmp = TempDir::new("tmp-copy");
        let (from, to) = (tmp_assets_dir(&tmp.0), tmp.0.join("p").join("assets"));
        fs::create_dir_all(&from).unwrap();
        let k = key('b');
        fs::write(from.join(k.as_str()), b"img").unwrap();
        copy_asset(&from, &to, &k).expect("copy ok");
        assert_eq!(fs::read(to.join(k.as_str())).unwrap(), b"img");
        assert!(tmp_leftovers(&to).is_empty());
        fs::write(from.join(k.as_str()), b"changed").unwrap();
        copy_asset(&from, &to, &k).expect("existing key ok");
        assert_eq!(fs::read(to.join(k.as_str())).unwrap(), b"img");
    }

    #[test]
    fn copy_asset_missing_or_non_file_source_is_e_save_with_relative_path() {
        let tmp = TempDir::new("tmp-copy-fail");
        let (from, to) = (tmp_assets_dir(&tmp.0), tmp.0.join("assets"));
        let k = key('c');
        let err = copy_asset(&from, &to, &k).expect_err("missing source");
        let rel = format!("assets/{}", k.as_str());
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", &rel)]));
        assert!(!format!("{err:?}").contains(&tmp.0.display().to_string()));
        assert_eq!(err.level(), log::Level::Error);
        assert!(err.cause().unwrap().starts_with("asset copy kind=NotFound"));
        fs::create_dir_all(from.join(k.as_str())).unwrap();
        copy_asset(&from, &to, &k).expect_err("dir source");
        assert!(!to.join(k.as_str()).exists());
    }

    #[cfg(unix)]
    #[test]
    fn copy_asset_rejects_symlink_source() {
        let tmp = TempDir::new("tmp-copy-link");
        let (from, to) = (tmp_assets_dir(&tmp.0), tmp.0.join("assets"));
        fs::create_dir_all(&from).unwrap();
        fs::write(tmp.0.join("secret"), b"s").unwrap();
        let k = key('d');
        std::os::unix::fs::symlink(tmp.0.join("secret"), from.join(k.as_str())).unwrap();
        copy_asset(&from, &to, &k).expect_err("link source");
        assert!(!to.join(k.as_str()).exists());
    }
}
