// TmpAssets::retain 테스트 — T19.5(백엔드): keep 밖 키의 메타·파일만 지우고 keep 안 키·인쇄 그림은 그대로.
use std::fs;

use super::tests::{code, png};
use super::*;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-retain-{pid}-{name}"));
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

/// 첨부 n 개(크기가 달라 키가 다름)와 메타에 없는 인쇄 그림 하나를 tmp 에 둔다.
fn filled(dir: &TempDir, n: u32) -> (TmpAssets, Vec<String>, PathBuf) {
    let tmp = TmpAssets::new(&dir.0);
    let keys = (1..=n)
        .map(|i| tmp.import_for_test("a.png", &png(i, i)).expect("key"))
        .collect();
    let print = tmp::tmp_assets_dir(&dir.0).join(format!("{}.png", "f".repeat(64)));
    fs::write(&print, b"print").expect("print image");
    (tmp, keys, print)
}

fn file(dir: &TempDir, key: &str) -> PathBuf {
    tmp::tmp_assets_dir(&dir.0).join(key)
}

#[test]
fn t19_5_retain_removes_only_keys_outside_keep() {
    let dir = TempDir::new("keep");
    let (tmp, keys, print) = filled(&dir, 3);
    let unknown = format!("{}.jpg", "0".repeat(64));
    let keep = vec![keys[0].clone(), unknown];
    assert_eq!(tmp.retain(&keep).expect("retain ok"), 2);
    assert!(tmp.get(&keys[0]).is_some());
    assert!(file(&dir, &keys[0]).is_file());
    for k in &keys[1..] {
        assert!(tmp.get(k).is_none(), "meta removed");
        assert!(!file(&dir, k).exists(), "file removed");
    }
    assert_eq!(fs::read(&print).unwrap(), b"print");
    assert_eq!(tmp.retain(&keep).expect("again ok"), 0);
}

#[test]
fn t19_5_retain_empty_keep_removes_all_attachments_but_not_print_image() {
    let dir = TempDir::new("empty");
    let (tmp, keys, print) = filled(&dir, 2);
    assert_eq!(tmp.retain(&[]).expect("retain ok"), 2);
    assert!(keys
        .iter()
        .all(|k| tmp.get(k).is_none() && !file(&dir, k).exists()));
    assert!(print.is_file());
}

#[test]
fn t19_5_retain_rejects_bad_keep_and_removes_nothing() {
    let dir = TempDir::new("bad");
    let (tmp, keys, print) = filled(&dir, 2);
    let too_many = vec![keys[0].clone(); TMP_MAX + 1];
    let err = tmp.retain(&too_many).expect_err("over limit");
    let limit = format!("0~{TMP_MAX}");
    let expected = AppError::new(ErrorCode::Format, &[("field", "keep"), ("example", &limit)]);
    assert_eq!(err, expected);
    for bad in ["../x.png", "a.png", "", &format!("{}.exe", "a".repeat(64))] {
        let keep = vec![keys[0].clone(), bad.to_owned()];
        assert_eq!(code(tmp.retain(&keep)), "E_FORMAT", "{bad:?}");
    }
    assert!(keys
        .iter()
        .all(|k| tmp.get(k).is_some() && file(&dir, k).is_file()));
    assert!(print.is_file());
    assert!(
        tmp.retain(&vec![keys[0].clone(); TMP_MAX]).is_ok(),
        "limit itself ok"
    );
}

/// retain 과 같은 내용 import 가 겹쳐도 "메타만 있고 파일 없음"이 남지 않는다(파일 지우기도 메타 락 안).
#[test]
fn t19_5_retain_racing_reimport_never_leaves_meta_without_file() {
    let dir = TempDir::new("race");
    for round in 0..20 {
        let (tmp, keys, _) = filled(&dir, 40);
        let go = std::sync::Barrier::new(2);
        std::thread::scope(|s| {
            s.spawn(|| {
                go.wait();
                tmp.retain(&[]).expect("retain ok");
            });
            go.wait();
            for i in 1..=40 {
                tmp.import_for_test("a.png", &png(i, i));
            }
        });
        for k in keys.iter().filter(|k| tmp.get(k).is_some()) {
            assert!(file(&dir, k).is_file(), "round {round}: no file {k}");
        }
    }
}
