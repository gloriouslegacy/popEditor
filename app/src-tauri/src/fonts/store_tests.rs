use super::*;
use crate::fonts::check::tests::{brand_fonts, builtin_data, renamed};

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
pub(in crate::fonts) struct TempDir(pub(in crate::fonts) PathBuf);

impl TempDir {
    pub(in crate::fonts) fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-fonts-{pid}-{name}"));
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

fn type_error(file: &str) -> AppError {
    AppError::new(
        ErrorCode::FileType,
        &[("file", file), ("allowed", check::ALLOWED)],
    )
}

#[test]
fn t11_3_woff_or_magic_mismatch_is_e_file_type() {
    let tmp = TempDir::new("type");
    let store = FontStore::new(&tmp.0);
    let (a, _) = brand_fonts();
    assert_eq!(store.upload("a.woff", &a, false), Err(type_error("a.woff")));
    assert_eq!(store.upload("a", &a, false), Err(type_error("a")));
    let woff = [b"wOFF".as_slice(), &a[4..]].concat();
    assert_eq!(
        store.upload("a.otf", &woff, false),
        Err(type_error("a.otf"))
    );
    assert_eq!(
        store.upload("a.ttf", b"OT", false),
        Err(type_error("a.ttf"))
    );
    assert!(store.entries().is_empty());
}

#[test]
fn t11_3_builtin_family_name_is_e_readonly_ignoring_case() {
    let tmp = TempDir::new("readonly");
    let store = FontStore::new(&tmp.0);
    let readonly = Err(AppError::new(ErrorCode::ReadOnly, &[]));
    let same = builtin_data("Pretendard-Bold.otf");
    assert_eq!(store.upload("p.otf", same, false), readonly);
    let upper = renamed("Pretendard-Regular.otf", "Pretendard", "PRETENDARD");
    assert_eq!(store.upload("p.otf", &upper, true), readonly);
    assert!(!tmp.0.join("fonts").exists(), "nothing written");
}

#[test]
fn t11_3_same_family_weight_conflicts_then_overwrite_replaces() {
    let tmp = TempDir::new("conflict");
    let store = FontStore::new(&tmp.0);
    let (a, b) = brand_fonts();
    let outcome = |status| UploadOutcome {
        status,
        family: "BrandSans1".into(),
        weight: 400,
    };
    assert_eq!(store.upload("A.OTF", &a, false), Ok(outcome("saved")));
    let key_a = store.entries()[0].key.clone();
    assert!(key_a.ends_with(".otf"));
    assert_eq!(store.upload("B.otf", &b, false), Ok(outcome("conflict")));
    assert_eq!(store.entries()[0].key, key_a, "conflict keeps the old font");
    assert_eq!(store.bytes("BrandSans1", 400).as_deref(), Some(&a[..]));

    assert_eq!(store.upload("B.otf", &b, true), Ok(outcome("saved")));
    let entries = store.entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].original_name, "B.otf");
    assert!(
        !tmp.0.join("fonts").join(&key_a).exists(),
        "old file removed"
    );
    assert!(tmp.0.join("fonts").join(&entries[0].key).is_file());
    assert_eq!(store.bytes("BrandSans1", 400).as_deref(), Some(&b[..]));

    // 같은 바이트로 다시 덮어써도 파일은 남는다(같은 키를 쓰는 항목이 있음).
    assert_eq!(store.upload("B.otf", &b, true), Ok(outcome("saved")));
    assert!(tmp.0.join("fonts").join(&entries[0].key).is_file());

    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(tmp.0.join("fonts/index.json")).unwrap()).unwrap();
    let expected = serde_json::json!({ "v": 1, "fonts": [{
        "family": "BrandSans1", "weight": 400, "italic": false,
        "key": entries[0].key, "embedding": "allowed", "originalName": "B.otf",
    }]});
    assert_eq!(saved, expected);
    assert_eq!(
        FontStore::new(&tmp.0).entries(),
        entries,
        "reload from disk"
    );
}

#[test]
fn t11_3_delete_upload_removes_file_and_builtin_is_e_readonly() {
    let tmp = TempDir::new("delete");
    let store = FontStore::new(&tmp.0);
    let (a, _) = brand_fonts();
    store.upload("a.otf", &a, false).expect("upload");
    let key = store.entries()[0].key.clone();
    assert_eq!(store.delete("BrandSans1", 700), Ok(false));
    assert_eq!(store.delete("BrandSans1", 400), Ok(true));
    assert!(store.entries().is_empty());
    assert!(!tmp.0.join("fonts").join(&key).exists());
    assert!(store.bytes("BrandSans1", 400).is_none());
    assert!(FontStore::new(&tmp.0).entries().is_empty());
    let readonly = Err(AppError::new(ErrorCode::ReadOnly, &[]));
    assert_eq!(store.delete("Pretendard", 400), readonly);
    assert_eq!(store.delete("noto sans kr", 700), readonly);
}

#[test]
fn t11_3_corrupt_index_is_empty_list_and_next_upload_rewrites_it() {
    let tmp = TempDir::new("corrupt");
    let fonts = tmp.0.join("fonts");
    fs::create_dir_all(&fonts).unwrap();
    let v2 = br#"{"v":2,"fonts":[]}"#;
    for bad in [&b"{not json"[..], v2] {
        fs::write(fonts.join(INDEX_FILE), bad).unwrap();
        assert!(FontStore::new(&tmp.0).entries().is_empty());
    }
    fs::write(fonts.join(CORRUPT_FILE), b"older").unwrap();
    let store = FontStore::new(&tmp.0);
    let (a, _) = brand_fonts();
    store
        .upload("a.otf", &a, false)
        .expect("upload after corrupt index");
    assert_eq!(FontStore::new(&tmp.0).entries().len(), 1);
    let kept = fs::read(fonts.join(CORRUPT_FILE)).unwrap();
    assert_eq!(kept, v2, "original preserved, older copy overwritten");
}

#[test]
fn t11_3_index_save_failure_is_e_save_and_leaves_no_new_file() {
    let tmp = TempDir::new("savefail");
    let fonts = tmp.0.join("fonts");
    fs::create_dir_all(fonts.join(INDEX_FILE)).unwrap();
    let store = FontStore::new(&tmp.0);
    let (a, _) = brand_fonts();
    let err = store.upload("a.otf", &a, false).expect_err("index blocked");
    let path = format!("fonts/{INDEX_FILE}");
    assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", &path)]));
    assert_eq!(err.level(), log::Level::Error);
    assert!(err.cause().unwrap().starts_with("index.json write"));
    let abs = tmp.0.display().to_string();
    assert!(!format!("{err:?}").contains(&abs), "absolute path");
    assert!(store.entries().is_empty());
    let names: Vec<_> = fs::read_dir(&fonts)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, [INDEX_FILE], "orphan font file removed");
}

#[test]
fn t11_3_load_index_drops_entries_with_bad_key_or_family() {
    let tmp = TempDir::new("dropbad");
    let fonts = tmp.0.join("fonts");
    fs::create_dir_all(&fonts).unwrap();
    let key = format!("{}.otf", "a".repeat(64));
    let entry = |family: &str, key: &str| {
        serde_json::json!({ "family": family, "weight": 400, "italic": false,
            "key": key, "embedding": "allowed", "originalName": "a.otf" })
    };
    let fonts_json = [
        entry("Good", &key),
        entry("BadKey", "../a.otf"),
        entry("Png", &format!("{}.png", "a".repeat(64))),
        entry("Zero\u{200B}", &key),
    ];
    let index = serde_json::json!({ "v": 1, "fonts": fonts_json });
    fs::write(fonts.join(INDEX_FILE), index.to_string()).unwrap();
    let entries = FontStore::new(&tmp.0).entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].family, "Good");
}
