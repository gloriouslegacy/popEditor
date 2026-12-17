use super::{
    check_lengths, cred_delete, cred_read, cred_status, cred_test_lock, cred_unlock, cred_write,
    CredStatus, PathLimit, UNIX_MAX, WINDOWS_MAX,
};
use std::io::ErrorKind::{InvalidInput, PermissionDenied};
use std::path::PathBuf;

fn assert_rejected(target: &str) {
    let kinds = [
        cred_write(target, "sk-x").map(drop),
        cred_read(target).map(drop),
        cred_delete(target),
        cred_status(target).map(drop),
    ]
    .map(|r| r.expect_err("rejected").kind());
    assert_eq!(kinds, [InvalidInput; 4], "{target:?}");
}

#[test]
fn cred_test_lock_acts_like_locked_keyring() {
    let (t, other) = ("popeditor-test:lock", "popeditor-test:lock-missing");
    let status = |t| cred_status(t).expect("status");
    assert_eq!(status(t), CredStatus::Missing);
    cred_write(t, "sk-x").expect("write");
    assert_eq!(status(t), CredStatus::Readable);

    cred_test_lock(false);
    assert_eq!(status(other), CredStatus::Missing);
    assert_eq!(cred_read(other).expect("read missing"), None);
    assert!(!cred_unlock().expect("unlock refused"));
    let kinds = [
        cred_read(t).map(drop),
        cred_delete(t),
        cred_write(t, "sk-y"),
    ]
    .map(|r| r.expect_err("locked").kind());
    assert_eq!(kinds, [PermissionDenied; 3]);
    assert_eq!(status(t), CredStatus::Locked);

    cred_test_lock(true);
    assert_eq!(status(t), CredStatus::Locked, "status never prompts");
    assert!(cred_unlock().expect("unlock"));
    assert_eq!(status(t), CredStatus::Readable);
    assert_eq!(cred_read(t).expect("read").as_deref(), Some("sk-x"));
    cred_delete(t).expect("delete");
}

#[test]
fn cred_target_empty_is_rejected() {
    assert_rejected("");
}

#[test]
fn cred_target_with_nul_is_rejected() {
    assert_rejected("popeditor-test:\0nul");
}

#[test]
fn cred_target_of_other_app_is_rejected() {
    assert_rejected("git:https://github.com");
}

#[test]
fn cred_target_over_256_chars_is_rejected() {
    let ok = format!("popeditor-test:{}", "가".repeat(256 - 15));
    cred_write(&ok, "sk-x").expect("256 chars allowed");
    cred_delete(&ok).expect("delete");
    assert_rejected(&format!("{ok}가"));
}

#[test]
fn open_url_rejects_non_https_before_os_call() {
    for url in [
        "http://a.example/",
        "file:///etc/passwd",
        "https://a.example/a b",
        "-x",
    ] {
        let err = super::open_url(url).expect_err("rejected");
        assert_eq!(err.kind(), InvalidInput, "{url}");
    }
}

#[test]
fn open_folder_rejects_relative_missing_or_file_before_os_call() {
    let file = std::env::current_exe().expect("test binary path");
    let missing = std::env::temp_dir().join("popeditor-test-no-such-folder");
    for path in [std::path::Path::new("relative/dir"), &missing, &file] {
        let err = super::open_folder(path).expect_err("rejected");
        assert_eq!(err.kind(), InvalidInput, "{path:?}");
    }
}

/// Windows 규칙을 Linux 에서도 시험한다: 이름·전체를 UTF-16 단위로 센다(한글도 1).
#[test]
fn windows_limits_count_utf16_units_up_to_259() {
    let win = |name: &str| {
        let units = |s: &str| s.encode_utf16().count();
        let path = format!(r"C:\out\{name}");
        check_lengths(units(name), units(&path), WINDOWS_MAX)
    };
    assert_eq!(win(&"가".repeat(252)), Ok(()));
    assert_eq!(win(&"가".repeat(253)), Err(PathLimit::Path));
    assert_eq!(win(&"a".repeat(256)), Err(PathLimit::Name));
}

#[test]
fn unix_limits_name_255_bytes_and_path_4095_bytes() {
    assert_eq!(check_lengths(255, 4095, UNIX_MAX), Ok(()));
    assert_eq!(check_lengths(256, 300, UNIX_MAX), Err(PathLimit::Name));
    assert_eq!(check_lengths(10, 4096, UNIX_MAX), Err(PathLimit::Path));
    assert_eq!(check_lengths(256, 4096, UNIX_MAX), Err(PathLimit::Name));
}

/// T20.5(폴더): 같은 경로는 처음 자리에 한 번만, 없는 폴더도 거르지 않는다.
#[test]
fn font_dirs_drop_duplicates_keep_order() {
    let p = PathBuf::from;
    let dirs = vec![p("/a"), p("/no/such/dir"), p("/a"), p("/b")];
    assert_eq!(
        super::unique(dirs),
        vec![p("/a"), p("/no/such/dir"), p("/b")]
    );
    let real = super::font_dirs();
    assert_eq!(super::unique(real.clone()), real);
}

/// T20.5(폴더, Linux): fontconfig 기본 4곳, HOME 이 없거나 비었거나 상대 경로면 시스템 쪽 둘만.
#[cfg(target_os = "linux")]
#[test]
fn linux_font_dirs_are_fixed_four() {
    use super::linux::font_dirs_from;
    let system = ["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from);
    let with_home = font_dirs_from(Some("/home/u".into()));
    let home = ["/home/u/.local/share/fonts", "/home/u/.fonts"].map(PathBuf::from);
    assert_eq!(with_home, [system.clone(), home].concat());
    for home in [None, Some(""), Some("rel/home")] {
        assert_eq!(font_dirs_from(home.map(Into::into)), system, "{home:?}");
    }
}

/// T20.5(폴더, Windows): 알려진 폴더가 먼저, 못 구하면 `%WINDIR%\Fonts`, 사용자 폴더는 `%LOCALAPPDATA%` 아래.
#[cfg(windows)]
#[test]
fn windows_font_dirs_known_then_windir_then_local() {
    use super::windows::font_dirs_from;
    let p = PathBuf::from;
    let env = |var: &str| match var {
        "WINDIR" => Some(r"C:\Windows".into()),
        "LOCALAPPDATA" => Some(r"C:\Users\u\AppData\Local".into()),
        _ => None,
    };
    let local = p(r"C:\Users\u\AppData\Local\Microsoft\Windows\Fonts");
    assert_eq!(
        font_dirs_from(Some(p(r"D:\Fonts")), env),
        vec![p(r"D:\Fonts"), local.clone()]
    );
    assert_eq!(
        font_dirs_from(None, env),
        vec![p(r"C:\Windows\Fonts"), local]
    );
    assert!(font_dirs_from(None, |_| Some(r"rel\dir".into())).is_empty());
}

#[test]
fn cred_empty_secret_is_rejected() {
    let t = "popeditor-test:empty-secret";
    let err = cred_write(t, "").expect_err("empty secret");
    assert_eq!(err.kind(), InvalidInput);
    assert_eq!(cred_read(t).expect("read"), None);
}
