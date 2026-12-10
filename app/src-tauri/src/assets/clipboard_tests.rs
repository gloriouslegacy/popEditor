// 클립보드 첨부 테스트(T5.14 백엔드) — 클립보드는 가짜 Reader, 파일은 임시 폴더의 실제 파일.
use std::cell::Cell;
use std::fs;

use super::super::tests::png;
use super::*;

/// 테스트마다 다른 폴더(데이터 폴더·복사한 파일). 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-clip-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(dir.join("files")).expect("create test dir");
        Self(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join("files").join(name);
        fs::write(&path, bytes).expect("write test file");
        path
    }

    fn tmp(&self) -> TmpAssets {
        TmpAssets::new(&self.0.join("data"))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="5"/></svg>"#;

fn files(paths: Vec<PathBuf>) -> impl Fn() -> Result<Clip, String> {
    move || Ok(Clip::Files(paths.clone()))
}

fn image(w: u32, h: u32, rgba: Vec<u8>) -> impl Fn() -> Result<Clip, String> {
    move || {
        let rgba = rgba.clone();
        Ok(Clip::Image { w, h, rgba })
    }
}

fn codes(p: &Pasted) -> Vec<String> {
    let wire = serde_json::to_value(&p.errors).expect("errors serialize");
    let list = wire.as_array().expect("array").iter();
    list.map(|e| e["code"].as_str().unwrap_or("").to_owned())
        .collect()
}

fn names(p: &Pasted) -> Vec<&str> {
    p.added.iter().map(|a| a.name.as_str()).collect()
}

/// 작은 노이즈(xorshift) — PNG 로 거의 줄지 않는 그림.
fn noise(len: usize) -> Vec<u8> {
    let mut x: u32 = 0x9E37_79B9;
    let mut step = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    };
    (0..len).map(|_| step() as u8).collect()
}

#[test]
fn t5_14_three_files_one_wrong_type_is_rejected_alone() {
    let d = TempDir::new("three");
    let paths = vec![
        d.file("a.png", &png(3, 2)),
        d.file("b.exe", b"MZ"),
        d.file("c.svg", SVG),
    ];
    let got = paste(&d.tmp(), &files(paths), 10, 1).expect("paste");
    assert_eq!(names(&got), ["a.png", "c.svg"]);
    assert_eq!(codes(&got), ["E_FILE_TYPE"]);
    assert_eq!(got.errors[0], type_error("b.exe"));
    assert!(!got.empty);
    assert_eq!(got.next_index, 1, "file list does not use the image number");
}

#[test]
fn t5_14_over_remaining_is_one_e_too_many_and_stops() {
    let d = TempDir::new("many");
    let paths = (0..4)
        .map(|i| d.file(&format!("{i}.png"), &png(i + 1, 1)))
        .collect();
    let got = paste(&d.tmp(), &files(paths), 2, 1).expect("paste");
    assert_eq!(names(&got), ["0.png", "1.png"]);
    assert_eq!(codes(&got), ["E_TOO_MANY"]);
    let msg = got.errors[0].message();
    assert_eq!(msg, "첨부 파일은(는) 최대 10개입니다");

    let full = paste(&d.tmp(), &image(1, 1, vec![0; 4]), 0, 5).expect("paste");
    assert!(full.added.is_empty());
    assert_eq!(
        (codes(&full), full.next_index),
        (vec!["E_TOO_MANY".to_owned()], 5)
    );
}

#[test]
fn t5_14_folder_link_device_and_relative_path_are_e_file_type() {
    let d = TempDir::new("kinds");
    let target = d.file("real.png", &png(1, 1));
    let folder = d.0.join("files").join("folder.png");
    fs::create_dir(&folder).expect("dir");
    let mut paths = vec![folder, PathBuf::from("host/share/x.png")];
    #[cfg(unix)]
    {
        let link = d.0.join("files").join("link.png");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        paths.extend([link, PathBuf::from("/dev/null")]);
    }
    let n = paths.len();
    let got = paste(&d.tmp(), &files(paths), 10, 1).expect("paste");
    assert!(got.added.is_empty());
    assert_eq!(codes(&got), vec!["E_FILE_TYPE"; n]);
    let causes: Vec<_> = got.errors.iter().map(|e| e.cause()).collect();
    assert_eq!(causes, vec![Some("not a regular file"); n]);
    assert!(target.exists());
}

#[test]
fn t5_14_same_file_twice_is_added_twice() {
    let d = TempDir::new("twice");
    let a = d.file("a.png", &png(4, 4));
    let got = paste(&d.tmp(), &files(vec![a.clone(), a]), 10, 1).expect("paste");
    assert_eq!(names(&got), ["a.png", "a.png"]);
    assert_eq!(got.added[0], got.added[1]);
    assert!(got.errors.is_empty());
}

#[test]
fn t5_14_image_is_stored_as_png_with_next_number() {
    let d = TempDir::new("png");
    let tmp = d.tmp();
    let rgba = [255, 0, 0, 255, 0, 0, 255, 128].repeat(3);
    let got = paste(&tmp, &image(3, 2, rgba), 10, 3).expect("paste");
    assert!(got.errors.is_empty() && !got.empty);
    let a = &got.added[0];
    assert_eq!(
        (a.name.as_str(), a.mime.as_str(), a.w, a.h),
        ("붙여넣은 이미지 3.png", "image/png", 3, 2)
    );
    assert_eq!(got.next_index, 4);
    let (info, path) = tmp.get(a.key.as_deref().expect("key")).expect("meta");
    assert_eq!(info.name, "붙여넣은 이미지 3.png");
    let stored = fs::read(path).expect("tmp file");
    assert!(stored.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn t5_14_png_over_20mb_becomes_jpg_on_white() {
    let d = TempDir::new("jpg");
    let (w, h) = (2400, 2400);
    let got = paste(&d.tmp(), &image(w, h, noise((w * h * 4) as usize)), 10, 1).expect("paste");
    assert!(got.errors.is_empty(), "{:?}", got.errors);
    let a = &got.added[0];
    assert_eq!(
        (a.name.as_str(), a.mime.as_str()),
        ("붙여넣은 이미지 1.jpg", "image/jpeg")
    );
    assert!(a.key.as_deref().is_some_and(|k| k.ends_with(".jpg")));
    assert_eq!(got.next_index, 2);

    let clear_black = encode_jpg(2, 2, &[0, 0, 0, 0].repeat(4)).expect("jpg");
    let white = encode_jpg(2, 2, &[255; 16]).expect("jpg");
    assert_eq!(
        clear_black, white,
        "transparent pixels are composited on white"
    );
}

#[test]
fn t5_14_over_pixel_limit_is_e_image_pixels_and_keeps_number() {
    let d = TempDir::new("pixels");
    let got = paste(&d.tmp(), &image(40_001, 1_000, Vec::new()), 10, 7).expect("paste");
    let want = [("file", "붙여넣은 이미지 7.png"), ("limit", "4천만")];
    assert_eq!(got.errors, [AppError::new(ErrorCode::ImagePixels, &want)]);
    assert!(got.added.is_empty());
    assert_eq!(got.next_index, 7);
}

#[test]
fn t5_14_nothing_usable_is_empty() {
    // SVG 그림 데이터만 있으면 read_os 가 그림을 읽지 않아 Nothing 이 된다.
    let d = TempDir::new("empty");
    let got = paste(&d.tmp(), &|| Ok(Clip::Nothing), 10, 1).expect("paste");
    assert!(got.empty && got.added.is_empty() && got.errors.is_empty());
    let wire = serde_json::to_value(&got).expect("serialize");
    let want = serde_json::json!({"added": [], "errors": [], "empty": true, "nextIndex": 1});
    assert_eq!(wire, want);
}

#[test]
fn t5_14_read_failure_is_e_clipboard_read() {
    let d = TempDir::new("fail");
    let err = paste(&d.tmp(), &|| Err("open: occupied".into()), 10, 1).unwrap_err();
    assert_eq!(err, AppError::new(ErrorCode::ClipboardRead, &[]));
    assert_eq!(err.message(), "클립보드를 읽지 못했습니다. 다시 시도하세요");
    assert_eq!(
        (err.level(), err.cause()),
        (log::Level::Error, Some("open: occupied"))
    );
}

#[test]
fn t5_14_direct_call_out_of_range_args_are_e_format_without_reading() {
    let d = TempDir::new("args");
    let read = Cell::new(0);
    let reader = || {
        read.set(read.get() + 1);
        Ok(Clip::Nothing)
    };
    let remaining = AppError::new(
        ErrorCode::Format,
        &[("field", "remaining"), ("example", "0~10")],
    );
    let index = AppError::new(
        ErrorCode::Format,
        &[("field", "nextIndex"), ("example", "1")],
    );
    for (r, n, want) in [
        (-1, 1, &remaining),
        (11, 1, &remaining),
        (0, 0, &index),
        (10, i64::MAX, &index),
    ] {
        assert_eq!(
            &paste(&d.tmp(), &reader, r, n).unwrap_err(),
            want,
            "remaining={r} next={n}"
        );
    }
    assert_eq!(read.get(), 0);
    assert!(paste(&d.tmp(), &reader, 0, 1).is_ok_and(|p| p.empty));
}

/// 실제 OS 클립보드(수동): 파일 탐색기에서 파일을 복사하거나 스크린샷을 찍은 뒤 실행해 읽은 종류를 본다.
#[test]
#[ignore = "manual: needs a desktop session clipboard"]
fn clipboard_real_os_read() {
    match read_os().expect("clipboard read") {
        Clip::Files(p) => println!("files={}", p.len()),
        Clip::Image { w, h, .. } => println!("image={w}x{h}"),
        Clip::Nothing => println!("nothing"),
    }
}
