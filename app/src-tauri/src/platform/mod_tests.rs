use super::{
    cred_delete, cred_read, cred_status, cred_test_lock, cred_unlock, cred_write, CredStatus,
};
use std::io::ErrorKind::{InvalidInput, PermissionDenied};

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
fn cred_empty_secret_is_rejected() {
    let t = "popeditor-test:empty-secret";
    let err = cred_write(t, "").expect_err("empty secret");
    assert_eq!(err.kind(), InvalidInput);
    assert_eq!(cred_read(t).expect("read"), None);
}
