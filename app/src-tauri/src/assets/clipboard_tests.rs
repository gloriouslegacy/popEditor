// 클립보드 첨부 테스트(T5.14 백엔드) — 클립보드는 가짜 Reader, 파일은 임시 폴더의 실제 파일.
use std::cell::Cell;
use std::fs;
use std::sync::atomic::AtomicUsize;
use std::time::Instant;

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

type Reader = Box<dyn FnOnce() -> Result<Clip, String> + Send>;

fn files(paths: Vec<PathBuf>) -> Reader {
    Box::new(move || Ok(Clip::Files(paths)))
}

fn image(w: u32, h: u32, rgba: Vec<u8>) -> Reader {
    Box::new(move || Ok(Clip::Image { w, h, rgba }))
}

/// 테스트마다 따로 자리(병렬 테스트끼리 앱의 `BUSY` 를 다투지 않게).
fn gate() -> &'static AtomicBool {
    Box::leak(Box::new(AtomicBool::new(false)))
}

fn run_in(tmp: &TmpAssets, read: Reader, language: &str, next: i64) -> Result<Pasted, AppError> {
    let wait = Duration::from_secs(5);
    paste_with(tmp, read, 10, next, language, gate(), wait)
}

fn run(tmp: &TmpAssets, read: Reader, remaining: i64, next: i64) -> Result<Pasted, AppError> {
    let wait = Duration::from_secs(5);
    paste_with(tmp, read, remaining, next, "ko", gate(), wait)
}

/// 신호가 올 때까지 멈추는 가짜 클립보드. 신호를 보내면 Nothing 을 돌려준다.
fn stuck() -> (Reader, mpsc::Sender<()>) {
    let (tx, rx) = mpsc::channel::<()>();
    let read: Reader = Box::new(move || {
        rx.recv().map_err(|e| format!("test signal {e}"))?;
        Ok(Clip::Nothing)
    });
    (read, tx)
}

fn wait_free(busy: &AtomicBool) {
    let start = Instant::now();
    while busy.load(Ordering::Acquire) {
        assert!(start.elapsed() < Duration::from_secs(5), "slot never freed");
        thread::sleep(Duration::from_millis(5));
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
    let got = run(&d.tmp(), files(paths), 10, 1).expect("paste");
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
    let got = run(&d.tmp(), files(paths), 2, 1).expect("paste");
    assert_eq!(names(&got), ["0.png", "1.png"]);
    assert_eq!(codes(&got), ["E_TOO_MANY"]);
    let want = [("field", "L_FIELD_ATTACH"), ("n", "10")];
    assert_eq!(got.errors[0], AppError::new(ErrorCode::TooMany, &want));
    let msg = got.errors[0].message();
    assert_eq!(msg, "첨부 파일은(는) 최대 10개입니다");

    let full = run(&d.tmp(), image(1, 1, vec![0; 4]), 0, 5).expect("paste");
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
    let paths = vec![folder, PathBuf::from("host/share/x.png")];
    let want = vec![Some("not a regular file"); 2];
    #[cfg(unix)]
    let (paths, want) = {
        let link = d.0.join("files").join("link.png");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        let unix_want = [Some("not a regular file"), Some("type checked before open")];
        (
            [paths, vec![link, PathBuf::from("/dev/null")]].concat(),
            [want, unix_want.to_vec()].concat(),
        )
    };
    let n = paths.len();
    let got = run(&d.tmp(), files(paths), 10, 1).expect("paste");
    assert!(got.added.is_empty());
    assert_eq!(codes(&got), vec!["E_FILE_TYPE"; n]);
    let causes: Vec<_> = got.errors.iter().map(|e| e.cause()).collect();
    assert_eq!(causes, want);
    assert!(target.exists());
}

#[test]
fn t5_14_same_file_twice_is_added_twice() {
    let d = TempDir::new("twice");
    let a = d.file("a.png", &png(4, 4));
    let got = run(&d.tmp(), files(vec![a.clone(), a]), 10, 1).expect("paste");
    assert_eq!(names(&got), ["a.png", "a.png"]);
    assert_eq!(got.added[0], got.added[1]);
    assert!(got.errors.is_empty());
}

#[test]
fn t5_14_image_is_stored_as_png_with_next_number() {
    let d = TempDir::new("png");
    let tmp = d.tmp();
    let rgba = [255, 0, 0, 255, 0, 0, 255, 128].repeat(3);
    let got = run(&tmp, image(3, 2, rgba), 10, 3).expect("paste");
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
    let got = run(&d.tmp(), image(w, h, noise((w * h * 4) as usize)), 10, 1).expect("paste");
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
    let got = run(&d.tmp(), image(40_001, 1_000, Vec::new()), 10, 7).expect("paste");
    let want = [("file", "붙여넣은 이미지 7.png"), ("limit", "40000000")];
    assert_eq!(got.errors, [AppError::new(ErrorCode::ImagePixels, &want)]);
    assert!(got.added.is_empty());
    assert_eq!(got.next_index, 7);
}

/// F14: 그림 기본 이름은 `language` 의 L_DEFAULT_PASTED 문구에 번호를 채운 것(오류 이름도 같은 이름).
#[test]
fn t14_10_pasted_image_name_follows_language() {
    let d = TempDir::new("lang");
    let red = || image(1, 1, vec![255, 0, 0, 255]);
    let names_in = |lang| names(&run_in(&d.tmp(), red(), lang, 2).expect("paste")).join("");
    assert_eq!(names_in("ko"), "붙여넣은 이미지 2.png");
    assert_eq!(names_in("en"), "Pasted image 2.png");
    let pixels = run_in(&d.tmp(), image(40_001, 1_000, Vec::new()), "en", 5).expect("paste");
    let want = AppError::new(
        ErrorCode::ImagePixels,
        &[("file", "Pasted image 5.png"), ("limit", "40000000")],
    );
    assert_eq!(pixels.errors, [want]);
}

/// T14.8: language 가 ko·en 밖이면 클립보드를 읽기 전에 E_FORMAT(field `language`).
#[test]
fn t14_8_wrong_language_is_e_format_without_reading() {
    let d = TempDir::new("badlang");
    let read = Arc::new(AtomicUsize::new(0));
    let want = AppError::new(
        ErrorCode::Format,
        &[("field", "language"), ("example", "ko")],
    );
    for lang in ["", "fr", "KO", "ko-KR", " en"] {
        let read = Arc::clone(&read);
        let reader: Reader = Box::new(move || {
            read.fetch_add(1, Ordering::Relaxed);
            Ok(Clip::Nothing)
        });
        let err = run_in(&d.tmp(), reader, lang, 1).unwrap_err();
        assert_eq!(err, want, "{lang:?}");
    }
    assert_eq!(read.load(Ordering::Relaxed), 0);
}

/// T14.5: 오류 params 는 문구 키·숫자만 — `file`(파일 이름, 화면 문구 아님) 밖 값에 한글 0.
#[test]
fn error_params_are_keys_and_numbers_without_hangul() {
    let d = TempDir::new("params");
    let pixels = run(&d.tmp(), image(40_001, 1_000, Vec::new()), 10, 1).expect("paste");
    let full = run(&d.tmp(), image(1, 1, vec![0; 4]), 0, 1).expect("paste");
    let a = d.file("a.png", &png(1, 1));
    let many = run(&d.tmp(), files(vec![a.clone(), a]), 1, 1).expect("paste");
    let format = run(&d.tmp(), files(Vec::new()), 11, 1).unwrap_err();
    let errors = [&pixels.errors[0], &full.errors[0], &many.errors[0], &format];
    let hangul = |c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}');
    for err in errors {
        let wire = serde_json::to_value(err).expect("serializes");
        let params = wire["params"].as_object().expect("params object");
        assert!(!params.is_empty(), "{wire}");
        for (k, v) in params.iter().filter(|(k, _)| *k != "file") {
            let v = v.as_str().expect("string param");
            assert!(!v.chars().any(hangul), "{} {k}={v}", wire["code"]);
        }
    }
}

#[test]
fn t5_14_nothing_usable_is_empty() {
    // SVG 그림 데이터만 있으면 read_os 가 그림을 읽지 않아 Nothing 이 된다.
    let d = TempDir::new("empty");
    let got = run(&d.tmp(), Box::new(|| Ok(Clip::Nothing)), 10, 1).expect("paste");
    assert!(got.empty && got.added.is_empty() && got.errors.is_empty());
    let wire = serde_json::to_value(&got).expect("serialize");
    let want = serde_json::json!({"added": [], "errors": [], "empty": true, "nextIndex": 1});
    assert_eq!(wire, want);
}

#[test]
fn t5_14_read_failure_is_e_clipboard_read() {
    let d = TempDir::new("fail");
    let err = run(&d.tmp(), Box::new(|| Err("open: occupied".into())), 10, 1).unwrap_err();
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
    let read = Arc::new(AtomicUsize::new(0));
    let reader = || -> Reader {
        let read = Arc::clone(&read);
        Box::new(move || {
            read.fetch_add(1, Ordering::Relaxed);
            Ok(Clip::Nothing)
        })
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
            &run(&d.tmp(), reader(), r, n).unwrap_err(),
            want,
            "remaining={r} next={n}"
        );
    }
    assert_eq!(read.load(Ordering::Relaxed), 0);
    assert!(run(&d.tmp(), reader(), 0, 1).is_ok_and(|p| p.empty));
}

#[test]
fn t5_14_thousands_of_failing_files_stop_at_row_cap_with_one_e_too_many() {
    let d = TempDir::new("flood");
    let paths = (0..5000)
        .map(|i| d.0.join("missing").join(format!("{i}.png")))
        .collect();
    let got = run(&d.tmp(), files(paths), 10, 1).expect("paste");
    let rows = popeditor_core::limits::get().attachments_max * ROWS_PER_SLOT;
    let codes = codes(&got);
    assert_eq!(codes.len(), rows, "errors stay within the row cap");
    assert_eq!(codes.iter().filter(|c| *c == "E_TOO_MANY").count(), 1);
    assert_eq!(codes.last().map(String::as_str), Some("E_TOO_MANY"));
    assert!(codes[..rows - 1].iter().all(|c| c == "E_FILE_BROKEN"));
}

#[test]
fn t5_14_wrong_type_is_rejected_before_open() {
    let d = TempDir::new("noopen");
    let opened = Cell::new(0);
    let open = |_: &Path, _: &str| {
        opened.set(opened.get() + 1);
        Ok(png(1, 1))
    };
    let tmp = d.tmp();
    for name in ["/x/b.exe", "/x/noext", "/x/a.png.txt"] {
        let err = from_file(&tmp, Path::new(name), &open).unwrap_err();
        let file = name.trim_start_matches("/x/");
        assert_eq!(
            (&err, err.cause()),
            (&type_error(file), Some("type checked before open"))
        );
    }
    assert_eq!(opened.get(), 0);
    assert!(from_file(&tmp, Path::new("/x/A.PNG"), &open).is_ok());
    assert_eq!(opened.get(), 1);
}

#[test]
fn t5_14_unc_and_device_paths_are_e_file_type() {
    let d = TempDir::new("unc");
    let paths: Vec<PathBuf> = [
        r"\\host\share\a.png",
        r"\\?\C:\a.png",
        r"\\.\pipe\a.png",
        "//host/share/a.png",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    let n = paths.len();
    let got = run(&d.tmp(), files(paths), 10, 1).expect("paste");
    assert_eq!(codes(&got), vec!["E_FILE_TYPE"; n]);
    let causes: Vec<_> = got.errors.iter().map(|e| e.cause()).collect();
    assert_eq!(causes, vec![Some("unc or device path"); n]);
}

#[test]
fn t5_14_read_timeout_is_e_clipboard_read_and_late_result_is_dropped() {
    let d = TempDir::new("timeout");
    let busy = gate();
    let (read, release) = stuck();
    let timeout = Duration::from_millis(100);
    let err = paste_with(&d.tmp(), read, 10, 1, "ko", busy, timeout).unwrap_err();
    assert_eq!(err, AppError::new(ErrorCode::ClipboardRead, &[]));
    assert_eq!(err.cause(), Some("timeout 100ms"));

    let held = run_on(&d.tmp(), busy).unwrap_err();
    let cause = held.cause();
    assert_eq!(
        cause,
        Some("busy: paste in progress"),
        "stuck reader still holds the slot"
    );

    release.send(()).expect("release reader");
    wait_free(busy);
    assert!(run_on(&d.tmp(), busy).is_ok_and(|p| p.empty));
}

#[test]
fn t5_14_second_concurrent_paste_is_rejected() {
    let d = TempDir::new("concurrent");
    let busy = gate();
    let (read, release) = stuck();
    let first = thread::scope(|s| {
        let tmp = d.tmp();
        let wait = Duration::from_secs(5);
        let first = s.spawn(move || paste_with(&tmp, read, 10, 1, "ko", busy, wait));
        while !busy.load(Ordering::Acquire) && !first.is_finished() {
            thread::sleep(Duration::from_millis(1));
        }
        let second = run_on(&d.tmp(), busy);
        assert_eq!(second.unwrap_err().cause(), Some("busy: paste in progress"));
        release.send(()).expect("release reader");
        first.join().expect("first paste thread")
    });
    assert!(first.is_ok_and(|p| p.empty));
}

/// 즉시 Nothing 을 돌려주는 붙여넣기(자리 다툼 확인용).
fn run_on(tmp: &TmpAssets, busy: &'static AtomicBool) -> Result<Pasted, AppError> {
    paste_with(
        tmp,
        Box::new(|| Ok(Clip::Nothing)),
        10,
        1,
        "ko",
        busy,
        Duration::from_secs(5),
    )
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
