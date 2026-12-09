// assets 가져오기 테스트 — T5.3 첨부 형식·크기·개수(+ 손상 E_FILE_BROKEN·tmp 비우기). 그림·PDF 는 코드로 만든 작은 바이트만.
use std::fs;

use serde_json::json;
use tauri::http::{HeaderMap, HeaderValue};

use super::*;

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-assets-{pid}-{name}"));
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

/// 헤더만 있는 PNG(시그니처 + IHDR). 크기 판별에는 이것으로 충분하다.
pub(super) fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

/// 한 페이지 PDF(MediaBox w×h, 빨간 사각형 하나). xref 오프셋을 실제로 계산한다.
pub(super) fn sample_pdf(w: u32, h: u32) -> Vec<u8> {
    let content = "1 0 0 rg 0 0 50 50 re f";
    let len = content.len();
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents 4 0 R >>"),
        format!("<< /Length {len} >>\nstream\n{content}\nendstream"),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", i + 1));
    }
    let (xref, size) = (out.len(), objects.len() + 1);
    out.push_str(&format!("xref\n0 {size}\n0000000000 65535 f \n"));
    for off in offsets {
        out.push_str(&format!("{off:010} 00000 n \n"));
    }
    let trailer = format!("<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n");
    out.push_str(&format!("trailer\n{trailer}"));
    out.into_bytes()
}

/// 오류 코드(`Display` 의 `E_…:` 앞부분).
pub(super) fn code<T: std::fmt::Debug>(r: Result<T, AppError>) -> String {
    let text = r.expect_err("rejected").to_string();
    text.split(':').next().unwrap_or_default().to_owned()
}

#[test]
fn t5_3_png_jpg_svg_pdf_are_stored_in_tmp_with_meta() {
    let dir = TempDir::new("store");
    let tmp = TmpAssets::new(&dir.0);
    let got = import(&tmp, "상품.PNG", &png(40, 30)).expect("png ok");
    let key = got.key.clone().expect("png has key");
    assert!(key.ends_with(".png"));
    let expected = Imported {
        key: Some(key.clone()),
        name: "상품.PNG".into(),
        mime: "image/png".into(),
        w: 40,
        h: 30,
    };
    assert_eq!(got, expected);
    let (info, path) = tmp.get(&key).expect("meta kept");
    let meta = (info.name.as_str(), info.mime.as_str(), info.w, info.h);
    assert_eq!(meta, ("상품.PNG", "image/png", 40, 30));
    assert_eq!(path, tmp::tmp_assets_dir(&dir.0).join(&key));
    assert_eq!(fs::read(&path).unwrap(), png(40, 30));
    let pdf = import(&tmp, "brochure.ai", &sample_pdf(200, 100)).expect("pdf-compatible ai ok");
    assert_eq!((pdf.mime.as_str(), pdf.w, pdf.h), ("image/png", 200, 100));
    let pdf_key = pdf.key.expect("first page drawn");
    let stored = fs::read(tmp::tmp_assets_dir(&dir.0).join(&pdf_key)).unwrap();
    assert!(stored.starts_with(b"\x89PNG"), "first page stored as png");
    assert!(tmp.get("0".repeat(64).as_str()).is_none());
}

#[test]
fn t5_3_unknown_type_or_magic_mismatch_is_e_file_type() {
    let dir = TempDir::new("type");
    let tmp = TmpAssets::new(&dir.0);
    for name in ["a.gif", "a.webp", "noext", "a.png.exe"] {
        let got = code(import(&tmp, name, &png(1, 1)));
        assert_eq!(got, "E_FILE_TYPE", "{name}");
    }
    let err = import(&tmp, "photo.jpg", &png(1, 1)).expect_err("png bytes named jpg");
    let allowed = [("file", "photo.jpg"), ("allowed", "png, jpg, svg, pdf, ai")];
    assert_eq!(err, AppError::new(ErrorCode::FileType, &allowed));
    assert_eq!(err.level(), log::Level::Info);
    assert!(!tmp::tmp_assets_dir(&dir.0).exists(), "nothing stored");
}

#[test]
fn t5_3_over_size_is_e_file_size_per_kind() {
    let dir = TempDir::new("size");
    let tmp = TmpAssets::new(&dir.0);
    let mut big = png(1, 1);
    big.resize(20 * MIB + 1, 0);
    let err = import(&tmp, "big.png", &big).expect_err("image over 20MB");
    let params = [("file", "big.png"), ("limit", "20")];
    assert_eq!(err, AppError::new(ErrorCode::FileSize, &params));
    big.truncate(20 * MIB);
    let at_limit = code(import(&tmp, "big.svg", &big));
    assert_eq!(at_limit, "E_FILE_BROKEN", "20MB passes size check, not svg");
    let mut pdf = sample_pdf(10, 10);
    pdf.resize(50 * MIB + 1, b' ');
    let err = import(&tmp, "big.pdf", &pdf).expect_err("pdf over 50MB");
    let params = [("file", "big.pdf"), ("limit", "50")];
    assert_eq!(err, AppError::new(ErrorCode::FileSize, &params));
}

/// 요청당 10개는 jobs 경계 몫. tmp 는 안전 상한 50(새 키만 셈), 같은 파일은 먼저 올린 이름 그대로.
#[test]
fn tmp_cap_counts_new_keys_only_and_same_file_keeps_first_name() {
    let dir = TempDir::new("count");
    let tmp = TmpAssets::new(&dir.0);
    let first = import(&tmp, "0.png", &png(1, 1)).unwrap().key;
    for i in 2..=TMP_MAX as u32 {
        import(&tmp, &format!("{i}.png"), &png(i, 1)).expect("within limit");
    }
    let err = import(&tmp, "51.png", &png(999, 1)).expect_err("51st new key");
    let params = [("field", "attachments"), ("n", "50")];
    assert_eq!(err, AppError::new(ErrorCode::TooMany, &params));
    let again = import(&tmp, "again.png", &png(1, 1)).expect("same key at cap");
    assert_eq!((again.key.clone(), again.name.as_str()), (first, "0.png"));
    let (info, _) = tmp.get(&again.key.unwrap()).unwrap();
    assert_eq!(info.name, "0.png", "first name kept in meta");
    let files = fs::read_dir(tmp::tmp_assets_dir(&dir.0)).unwrap().count();
    assert_eq!(files, TMP_MAX, "rejected file is not written");
}

/// 변환은 동시에 1건만: 다른 가져오기가 변환 중이면 기다리고, 그동안 조회는 막히지 않는다.
#[test]
fn import_waits_while_another_conversion_runs() {
    let dir = TempDir::new("one");
    let tmp = TmpAssets::new(&dir.0);
    let held = tmp.convert.lock().unwrap();
    std::thread::scope(|s| {
        let worker = s.spawn(|| import(&tmp, "a.png", &png(3, 3)));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!worker.is_finished(), "second conversion waits");
        assert!(tmp.get(&"0".repeat(64)).is_none(), "lookup not blocked");
        drop(held);
        assert!(worker.join().unwrap().is_ok());
    });
}

#[test]
fn broken_image_or_non_pdf_ai_is_e_file_broken() {
    let dir = TempDir::new("broken");
    let tmp = TmpAssets::new(&dir.0);
    let truncated = &png(10, 10)[..12];
    let err = import(&tmp, "cut.png", truncated).expect_err("truncated png");
    let params = [("file", "cut.png")];
    assert_eq!(err, AppError::new(ErrorCode::FileBroken, &params));
    // 크기 0 PNG · PDF 호환이 아닌 옛 .ai(PostScript) · 헤더만 있는 PDF.
    let zero = png(0, 10);
    let cases: [(&str, &[u8]); 3] = [
        ("zero.png", &zero),
        ("old.ai", b"%!PS-Adobe-3.0\n%%EOF"),
        ("x.pdf", b"%PDF-1.4\ngarbage"),
    ];
    for (name, bytes) in cases {
        assert_eq!(code(import(&tmp, name, bytes)), "E_FILE_BROKEN", "{name}");
    }
    assert!(!tmp::tmp_assets_dir(&dir.0).exists(), "nothing stored");
}

#[test]
fn t5_10_svg_is_stored_as_cleaned_copy() {
    let dir = TempDir::new("svg");
    let tmp = TmpAssets::new(&dir.0);
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80" onload="alert(1)"><script>alert(2)</script><rect width="10" height="10" onclick="x()"/></svg>"#;
    let got = import(&tmp, "logo.svg", svg).expect("svg ok");
    let meta = (got.mime.as_str(), got.w, got.h);
    assert_eq!(meta, ("image/svg+xml", 120, 80));
    let stored = fs::read_to_string(tmp::tmp_assets_dir(&dir.0).join(got.key.unwrap())).unwrap();
    for bad in ["script", "alert", "onload", "onclick"] {
        assert!(!stored.contains(bad), "{bad} removed: {stored}");
    }
    assert!(stored.contains("<rect"), "drawing kept");
}

#[test]
fn clear_empties_tmp_folder_and_meta() {
    let dir = TempDir::new("clear");
    let tmp = TmpAssets::new(&dir.0);
    tmp.clear().expect("missing tmp ok");
    let key = import(&tmp, "a.png", &png(2, 2)).unwrap().key.unwrap();
    tmp.clear().expect("clear ok");
    assert!(tmp.get(&key).is_none());
    assert!(!dir.0.join("tmp").exists());
    for i in 1..=TMP_MAX as u32 {
        import(&tmp, "b.png", &png(i, 1)).expect("count restarts after clear");
    }
}

#[test]
fn clean_name_hides_control_and_format_chars() {
    let hidden = "a\u{202E}gnp\u{200B}x\u{FEFF}\u{E0041}\u{AD}\t.exe";
    assert_eq!(clean_name(hidden), "a?gnp?x????.exe");
    let plain = "봄 세일 포스터 (최종).png";
    assert_eq!(clean_name(plain), plain);
    let long = clean_name(&"가".repeat(300));
    assert_eq!(long.chars().count(), NAME_MAX_CHARS);
}

#[test]
fn upload_args_reads_raw_body_and_decoded_name_only() {
    let name_header = |v: &'static str| {
        HeaderMap::from_iter([(NAME_HEADER.parse().unwrap(), HeaderValue::from_static(v))])
    };
    let headers = name_header("%EC%83%81%ED%92%88%0A.png");
    let raw = InvokeBody::Raw(vec![1, 2]);
    let (name, bytes) = upload_args(&headers, &raw);
    assert_eq!(name, "상품?.png");
    assert_eq!(bytes.unwrap(), &[1u8, 2][..]);
    let json = InvokeBody::Json(json!({ "path": "/etc/passwd" }));
    let (_, bytes) = upload_args(&headers, &json);
    assert_eq!(code(bytes), "E_FILE_TYPE");
    for bad in [HeaderMap::new(), name_header("%zz")] {
        let (name, bytes) = upload_args(&bad, &raw);
        assert_eq!(name, "?");
        assert!(bytes.is_err());
    }
}
