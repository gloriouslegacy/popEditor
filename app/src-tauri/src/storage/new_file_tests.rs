use super::*;
use crate::storage::tests::{tmp_leftovers, TempDir};

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read test dir")
        .map(|e| {
            e.expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn writes_new_file_with_content_and_no_tmp() {
    let tmp = TempDir::new("newfile-ok");
    let size = write_new(&tmp.0, "봄세일_1.png", |w| {
        w.write_all(b"part1-")?;
        w.write_all(b"part2")
    })
    .expect("write ok");
    assert_eq!(size, 11);
    assert_eq!(
        fs::read(tmp.0.join("봄세일_1.png")).unwrap(),
        b"part1-part2"
    );
    assert_eq!(names(&tmp.0), ["봄세일_1.png"]);
}

/// T9.5: 같은 이름이 있으면 덮어쓰지 않고 AlreadyExists, 쓰기 함수도 부르지 않는다.
#[test]
fn existing_name_is_refused_and_kept() {
    let tmp = TempDir::new("newfile-exists");
    fs::write(tmp.0.join("a.png"), b"old").unwrap();
    let err = write_new(&tmp.0, "a.png", |_| panic!("must not write")).expect_err("must fail");
    assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(tmp.0.join("a.png")).unwrap(), b"old");
    assert_eq!(names(&tmp.0), ["a.png"]);
}

#[cfg(unix)]
#[test]
fn symlink_name_is_refused_and_target_kept() {
    let tmp = TempDir::new("newfile-link");
    let target = tmp.0.join("target.txt");
    fs::write(&target, b"keep").unwrap();
    std::os::unix::fs::symlink(&target, tmp.0.join("live.png")).unwrap();
    std::os::unix::fs::symlink(tmp.0.join("missing"), tmp.0.join("dangling.png")).unwrap();
    for name in ["live.png", "dangling.png"] {
        let err = write_new(&tmp.0, name, |w| w.write_all(b"new")).expect_err("must fail");
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists, "{name}");
    }
    assert_eq!(fs::read(&target).unwrap(), b"keep");
    assert!(!tmp.0.join("missing").exists());
    assert_eq!(names(&tmp.0), ["dangling.png", "live.png", "target.txt"]);
}

#[test]
fn failure_mid_write_removes_tmp_and_placeholder() {
    let tmp = TempDir::new("newfile-fail");
    let err = write_new(&tmp.0, "a.pdf", |w| {
        w.write_all(&[7; 100_000])?;
        Err(io::Error::other("render failed"))
    })
    .expect_err("must fail");
    assert_eq!(err.to_string(), "render failed");
    assert!(names(&tmp.0).is_empty());
    assert!(tmp_leftovers(&tmp.0).is_empty());
}

#[test]
fn changed_placeholder_is_kept_on_failure() {
    let tmp = TempDir::new("newfile-changed");
    let path = tmp.0.join("a.png");
    let err = write_new(&tmp.0, "a.png", |_| {
        fs::write(&path, b"other")?;
        Err(io::Error::other("render failed"))
    })
    .expect_err("must fail");
    assert_eq!(err.to_string(), "render failed");
    assert_eq!(fs::read(&path).unwrap(), b"other");
    assert!(tmp_leftovers(&tmp.0).is_empty());
}

#[test]
fn tmp_name_collision_is_not_already_exists() {
    let tmp = TempDir::new("newfile-tmpclash");
    let taken = tmp.0.join(".popeditor-tmp-taken.tmp");
    fs::write(&taken, b"x").unwrap();
    let err = open_tmp(&taken).expect_err("must fail");
    assert_ne!(err.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&taken).unwrap(), b"x");
}

#[test]
fn name_must_be_one_component() {
    let tmp = TempDir::new("newfile-name");
    for name in [
        "", ".", "..", "../a.png", "a/b.png", "a.png/", "./a.png", "/a.png",
    ] {
        let err = write_new(&tmp.0, name, |w| w.write_all(b"x")).expect_err(name);
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "{name:?}");
    }
    assert!(names(&tmp.0).is_empty());
}
