// 출력 폴더 정하기 시험(folder.rs 의 `mod tests`): 마지막 폴더 있음·없음·사라짐·상대 경로·UNC, 기본 폴더 대체.
use std::fs;

use super::*;

/// 시험마다 다른 임시 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-export-folder-{pid}-{name}"));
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

fn fallback() -> PathBuf {
    std::env::temp_dir().join("popeditor-export-default")
}

fn resolved(last: Option<PathBuf>) -> Folder {
    resolve(last, || Ok(fallback())).unwrap()
}

#[test]
fn existing_last_folder_is_used() {
    let tmp = TempDir::new("last");
    let folder = resolved(Some(tmp.0.clone()));
    assert_eq!(
        folder,
        Folder {
            path: tmp.0.clone(),
            reverted: false
        }
    );
}

#[test]
fn no_last_folder_is_default_without_revert() {
    let folder = resolved(None);
    assert_eq!(
        folder,
        Folder {
            path: fallback(),
            reverted: false
        }
    );
}

#[test]
fn unusable_last_folder_reverts_to_default() {
    let tmp = TempDir::new("gone");
    let file = tmp.0.join("file.txt");
    fs::write(&file, b"x").unwrap();
    let cases = [
        tmp.0.join("missing"),
        file,
        PathBuf::from("relative/dir"),
        PathBuf::from(r"\\server\share\out"),
        PathBuf::from(r"\\?\C:\out"),
        PathBuf::from(r"\\.\COM1"),
    ];
    for last in cases {
        let folder = resolved(Some(last.clone()));
        let want = Folder {
            path: fallback(),
            reverted: true,
        };
        assert_eq!(folder, want, "{last:?}");
    }
}

/// 고른 폴더가 네트워크·장치 경로면 저장하지 않고 E_FORMAT(field 키). 이 컴퓨터의 절대 경로는 통과.
#[test]
fn picked_network_or_device_folder_is_format_error() {
    let want = AppError::new(
        ErrorCode::Format,
        &[
            ("field", "L_FIELD_EXPORT_FOLDER"),
            ("example", platform::LOCAL_DIR_EXAMPLE),
        ],
    );
    for bad in [r"\\server\share", r"\\?\C:\x", r"\\.\COM1", "relative"] {
        assert_eq!(check_picked(Path::new(bad)), Err(want.clone()), "{bad}");
    }
    assert_eq!(check_picked(&std::env::temp_dir()), Ok(()));
}

#[cfg(windows)]
#[test]
fn windows_accepts_only_drive_paths() {
    for bad in [
        r"//server/share/x",
        r"\\server\share",
        r"\\?\C:\x",
        r"\\.\COM1",
    ] {
        assert!(!platform::is_local_absolute(Path::new(bad)), "{bad}");
    }
    assert!(platform::is_local_absolute(Path::new(r"C:\x")));
}

#[test]
fn default_is_never_called_when_last_is_usable() {
    let tmp = TempDir::new("lazy");
    let failing = || Err(AppError::new(ErrorCode::Save, &[("path", APP_DIR)]));
    assert!(resolve(Some(tmp.0.clone()), failing).is_ok());
    assert!(resolve(None, failing).is_err());
}

#[test]
fn default_dir_prefers_existing_documents_then_home() {
    let tmp = TempDir::new("default");
    let docs = tmp.0.join("Documents");
    fs::create_dir(&docs).unwrap();
    let home = tmp.0.join("home");
    let got = default_dir(Some(docs.clone()), Some(home.clone())).unwrap();
    assert_eq!(got, docs.join("popEditor"));
    let missing_docs = tmp.0.join("NoDocs");
    let got = default_dir(Some(missing_docs), Some(home.clone())).unwrap();
    assert_eq!(got, home.join("popEditor"));
    assert_eq!(
        default_dir(None, Some(home.clone())).unwrap(),
        home.join("popEditor")
    );
}

#[test]
fn default_dir_without_documents_or_home_is_save_error() {
    let err = default_dir(None, None).unwrap_err();
    assert_eq!(
        err,
        AppError::new(ErrorCode::Save, &[("path", "popEditor")])
    );
}

#[test]
fn folder_serializes_path_as_text() {
    let folder = Folder {
        path: PathBuf::from("/home/a/popEditor"),
        reverted: true,
    };
    let json = serde_json::to_value(&folder).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"path": "/home/a/popEditor", "reverted": true})
    );
}
