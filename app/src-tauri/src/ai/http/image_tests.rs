// ai http image 테스트: 축소·방언 조각 모양·연결별 한도·원본 불변·거부(spec F12 T12.14).
// 테스트 이미지는 손으로 만든다(무압축 PNG, 블록당 2비트인 회색 JPEG) — 앱 크레이트에 인코더 의존이 없다.
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use popeditor_render::FitError;
use serde_json::json;

use super::{base64, parts, ImageError, Shape, MB};
use crate::ai::http::client::Timing;
use crate::ai::http::fake_server::{FakeServer, Step};
use crate::ai::http::run::Route;
use crate::ai::model;
use crate::ai::run::{run_with, Attachment, Http, ImageExt, RunInput};
use crate::error::{AppError, ErrorCode};

fn edge() -> u32 {
    popeditor_core::limits::get().attachment_image_max_edge_px
}

fn mb(bytes: usize) -> usize {
    bytes / MB
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-image-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    fn put(&self, name: &str, bytes: &[u8]) -> Attachment {
        let source = self.0.join(name);
        fs::write(&source, bytes).expect("write attachment");
        let ext = name.rsplit('.').next().expect("ext");
        let ext = ImageExt::parse(ext).expect("known ext");
        let name = name.to_owned();
        Attachment { source, ext, name }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 * (c & 1));
        }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// 무압축(deflate stored 블록) 8비트 PNG. `channels` 1 = 회색, 4 = RGBA. 메타데이터 청크 없음.
fn png(w: u32, h: u32, channels: u8) -> Vec<u8> {
    let row = w as usize * usize::from(channels);
    let mut raw = Vec::with_capacity((row + 1) * h as usize);
    for y in 0..h {
        raw.push(0);
        raw.extend((0..row).map(|x| (x as u32 ^ y) as u8));
    }
    let mut zlib = vec![0x78, 0x01];
    let last = raw.len().div_ceil(65_535) - 1;
    for (i, block) in raw.chunks(65_535).enumerate() {
        let len = u16::try_from(block.len()).unwrap();
        zlib.push(u8::from(i == last));
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    let color = if channels == 4 { 6 } else { 0 };
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, color, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn segment(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
    out.extend_from_slice(body);
}

/// 회색 기준선 JPEG. 허프만 표가 부호 '0' 하나뿐이라 블록마다 DC 차 0·EOB = 2비트(0).
fn jpeg(w: u16, h: u16) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    let mut dqt = vec![0];
    dqt.extend([1u8; 64]);
    segment(&mut out, 0xDB, &dqt);
    let ([hh, hl], [wh, wl]) = (h.to_be_bytes(), w.to_be_bytes());
    segment(&mut out, 0xC0, &[8, hh, hl, wh, wl, 1, 1, 0x11, 0]);
    for class in [0x00, 0x10] {
        let mut dht = vec![class, 1];
        dht.extend([0u8; 15]);
        dht.push(0);
        segment(&mut out, 0xC4, &dht);
    }
    segment(&mut out, 0xDA, &[1, 1, 0x00, 0, 63, 0]);
    let blocks = usize::from(w.div_ceil(8)) * usize::from(h.div_ceil(8));
    out.resize(out.len() + (blocks * 2).div_ceil(8), 0);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn unbase64(text: &str) -> Vec<u8> {
    let value = |c: u8| {
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        alphabet.iter().position(|&a| a == c).expect("base64 char") as u32
    };
    let mut out = Vec::new();
    for quad in text.as_bytes().chunks(4) {
        let n = quad
            .iter()
            .enumerate()
            .filter(|&(_, &c)| c != b'=')
            .fold(0u32, |n, (i, &c)| n | (value(c) << (18 - 6 * i)));
        let keep = quad.iter().filter(|&&c| c != b'=').count() - 1;
        out.extend_from_slice(&n.to_be_bytes()[1..=keep]);
    }
    out
}

/// Anthropic 조각의 (media_type, 디코드한 바이트).
fn anthropic_image(part: &serde_json::Value) -> (&str, Vec<u8>) {
    let source = &part["source"];
    let mime = source["media_type"].as_str().expect("media_type");
    (mime, unbase64(source["data"].as_str().expect("data")))
}

fn size(bytes: &[u8]) -> (usize, usize) {
    let s = imagesize::blob_size(bytes).expect("image header");
    (s.width, s.height)
}

#[test]
fn base64_matches_rfc4648_vectors() {
    let cases = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];
    for (raw, want) in cases {
        assert_eq!(base64(raw.as_bytes()), want, "{raw:?}");
    }
    assert_eq!(base64(&[0xFB, 0xFF, 0xBF]), "+/+/");
    assert_eq!(unbase64(&base64(&[0, 1, 2, 250, 251])), [0, 1, 2, 250, 251]);
}

#[test]
fn large_png_and_jpeg_shrink_to_max_long_edge() {
    let dir = TempDir::new("shrink");
    let files = [
        dir.put("wide.png", &png(3000, 1000, 1)),
        dir.put("tall.jpg", &jpeg(1000, 3000)),
    ];
    let got = parts(Shape::Anthropic, &files, 0).expect("parts");
    let [(png_mime, png_out), (jpg_mime, jpg_out)] = [0, 1].map(|i| anthropic_image(&got[i]));
    let (long, short) = (edge() as usize, (edge() as usize * 1000 + 1500) / 3000);
    assert_eq!((png_mime, size(&png_out)), ("image/png", (long, short)));
    assert_eq!((jpg_mime, size(&jpg_out)), ("image/jpeg", (short, long)));
}

#[test]
fn small_images_go_as_original_bytes() {
    let dir = TempDir::new("small");
    let at_edge = u16::try_from(edge()).expect("edge fits jpeg");
    let (small_png, small_jpg) = (png(100, 50, 4), jpeg(64, at_edge));
    let files = [dir.put("a.png", &small_png), dir.put("b.jpeg", &small_jpg)];
    let got = parts(Shape::Anthropic, &files, 0).expect("parts");
    assert_eq!(anthropic_image(&got[0]), ("image/png", small_png));
    assert_eq!(anthropic_image(&got[1]), ("image/jpeg", small_jpg));
}

#[test]
fn original_file_bytes_are_unchanged() {
    let dir = TempDir::new("original");
    let (big_png, big_jpg) = (png(2500, 300, 1), jpeg(2100, 100));
    let files = [dir.put("p.png", &big_png), dir.put("j.jpg", &big_jpg)];
    parts(Shape::Gemini, &files, 0).expect("parts");
    assert_eq!(fs::read(&files[0].source).expect("read png"), big_png);
    assert_eq!(fs::read(&files[1].source).expect("read jpg"), big_jpg);
}

#[test]
fn parts_have_dialect_shapes() {
    let dir = TempDir::new("shapes");
    let bytes = png(10, 10, 1);
    let files = [dir.put("s.png", &bytes)];
    let data = base64(&bytes);
    let cases = [
        (
            Shape::Anthropic,
            json!({ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": data } }),
        ),
        (
            Shape::OpenAi,
            json!({ "type": "input_image", "image_url": format!("data:image/png;base64,{data}"), "detail": "auto" }),
        ),
        (
            Shape::Gemini,
            json!({ "inline_data": { "mime_type": "image/png", "data": data } }),
        ),
    ];
    for (shape, want) in cases {
        assert_eq!(parts(shape, &files, 0).expect("parts"), [want], "{shape:?}");
    }
    let jpg = [dir.put("s.jpg", &jpeg(8, 8))];
    let got = parts(Shape::Gemini, &jpg, 0).expect("parts");
    assert_eq!(got[0]["inline_data"]["mime_type"], "image/jpeg");
}

const PROMPT: &str = "포스터 시안";

/// PNG 하나·JPEG 하나의 방언 조각(2개).
fn two_parts(shape: Shape, name: &str) -> Vec<serde_json::Value> {
    let dir = TempDir::new(name);
    let (a, b) = (png(10, 10, 1), jpeg(8, 8));
    let files = [dir.put("a.png", &a), dir.put("b.jpg", &b)];
    let got = parts(shape, &files, PROMPT.len()).expect("parts");
    assert_eq!(got.len(), 2);
    got
}

fn user_content(body: &[u8], pointer: &str) -> serde_json::Value {
    let v: serde_json::Value = serde_json::from_slice(body).expect("json body");
    v.pointer(pointer).cloned().expect(pointer)
}

#[test]
fn anthropic_body_puts_images_before_text() {
    use super::super::anthropic::body;
    let plain = user_content(&body("m", None, PROMPT, Vec::new()), "/messages");
    assert_eq!(plain, json!([{ "role": "user", "content": PROMPT }]));
    let imgs = two_parts(Shape::Anthropic, "body-anthropic");
    let got = user_content(
        &body("m", None, PROMPT, imgs.clone()),
        "/messages/0/content",
    );
    let text = json!({ "type": "text", "text": PROMPT });
    assert_eq!(got, json!([imgs[0], imgs[1], text]));
}

#[test]
fn openai_body_puts_input_text_before_images() {
    use super::super::openai::body;
    let plain = user_content(&body("m", None, PROMPT, Vec::new()), "/input");
    assert_eq!(plain, json!([{ "role": "user", "content": PROMPT }]));
    let imgs = two_parts(Shape::OpenAi, "body-openai");
    let got = user_content(&body("m", None, PROMPT, imgs.clone()), "/input/0/content");
    let text = json!({ "type": "input_text", "text": PROMPT });
    assert_eq!(got, json!([text, imgs[0], imgs[1]]));
}

#[test]
fn gemini_body_puts_inline_data_before_text() {
    use super::super::gemini::body;
    let plain = user_content(&body(None, PROMPT, Vec::new()), "/contents");
    let text = json!({ "text": PROMPT });
    assert_eq!(plain, json!([{ "role": "user", "parts": [text] }]));
    let imgs = two_parts(Shape::Gemini, "body-gemini");
    let got = user_content(&body(None, PROMPT, imgs.clone()), "/contents/0/parts");
    assert_eq!(got, json!([imgs[0], imgs[1], text]));
}

/// base64 가 Anthropic 이미지 한도(10MB)를 조금 넘는(약 10.9MB) 긴 변 상한×1000 RGBA PNG. 상한 이하라 원본 그대로 실린다.
fn heavy(dir: &TempDir, name: &str) -> Attachment {
    let a = dir.put(name, &png(edge(), 1000, 4));
    let len = fs::metadata(&a.source).expect("heavy size").len() as usize;
    assert!(len.div_ceil(3) * 4 > popeditor_core::limits::get().anthropic_image_max_base64_bytes);
    a
}

fn too_large(r: Result<Vec<serde_json::Value>, ImageError>) -> (String, usize) {
    match r {
        Err(ImageError::TooLarge {
            file_name,
            limit_mb,
        }) => (file_name, limit_mb),
        other => panic!("want TooLarge, got {:?}", other.map(|v| v.len())),
    }
}

#[test]
fn anthropic_rejects_image_over_10mb_base64() {
    let dir = TempDir::new("anthropic");
    let small = dir.put("ok.png", &png(10, 10, 1));
    let files = [small, heavy(&dir, "big.png")];
    let l = popeditor_core::limits::get();
    let got = too_large(parts(Shape::Anthropic, &files, l.gemini_request_max_bytes));
    assert_eq!(
        got,
        ("big.png".to_owned(), mb(l.anthropic_image_max_base64_bytes))
    );
}

#[test]
fn google_counts_text_and_images_against_request_limit() {
    let dir = TempDir::new("google");
    let l = popeditor_core::limits::get();
    let (max, image_max) = (
        l.gemini_request_max_bytes,
        l.anthropic_image_max_base64_bytes,
    );
    let files = [heavy(&dir, "one.png"), heavy(&dir, "two.png")];
    let got = too_large(parts(Shape::Gemini, &files, 0));
    assert_eq!(got, ("two.png".to_owned(), mb(max)));
    let got = too_large(parts(Shape::Gemini, &files[..1], max - image_max));
    assert_eq!(got, ("one.png".to_owned(), mb(max)));
    assert_eq!(parts(Shape::Gemini, &files[..1], 0).expect("fits").len(), 1);
}

#[test]
fn openai_allows_requests_up_to_limit() {
    let dir = TempDir::new("openai");
    let l = popeditor_core::limits::get();
    let (max, image_max) = (
        l.openai_request_max_bytes,
        l.anthropic_image_max_base64_bytes,
    );
    let files = [heavy(&dir, "one.png"), heavy(&dir, "two.png")];
    assert_eq!(parts(Shape::OpenAi, &files, 0).expect("fits").len(), 2);
    let got = too_large(parts(Shape::OpenAi, &files[..1], max - image_max));
    assert_eq!(got, ("one.png".to_owned(), mb(max)));
}

#[test]
fn unsupported_broken_and_missing_files_are_rejected() {
    let dir = TempDir::new("reject");
    let svg = [dir.put("logo.svg", b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>")];
    let r = parts(Shape::Anthropic, &svg, 0);
    assert!(
        matches!(&r, Err(ImageError::Unsupported { file_name }) if file_name == "logo.svg"),
        "{r:?}"
    );
    let broken = [dir.put("bad.png", b"not a png")];
    let r = parts(Shape::OpenAi, &broken, 0);
    assert!(
        matches!(&r, Err(ImageError::Fit { file_name, .. }) if file_name == "bad.png"),
        "{r:?}"
    );
    let mut missing = dir.put("gone.jpg", b"");
    missing.source = dir.0.join("nothing").join("gone.jpg");
    let r = parts(Shape::Gemini, &[missing], 0);
    assert!(
        matches!(&r, Err(ImageError::Read { file_name, source })
            if file_name == "gone.jpg" && source.kind() == std::io::ErrorKind::NotFound),
        "{r:?}"
    );
}

#[test]
fn too_many_pixels_is_rejected_before_decoding() {
    let dir = TempDir::new("pixels");
    let files = [dir.put("huge.jpg", &jpeg(8000, 6000))];
    let r = parts(Shape::Anthropic, &files, 0);
    assert!(
        matches!(&r, Err(ImageError::Fit { file_name, source: FitError::TooManyPixels { .. } })
            if file_name == "huge.jpg"),
        "{r:?}"
    );
}

#[test]
fn directory_is_read_error() {
    let dir = TempDir::new("not-file");
    let mut a = dir.put("folder.png", b"");
    a.source = dir.0.clone();
    let r = parts(Shape::Gemini, &[a], 0);
    // Windows 는 폴더 열기부터 PermissionDenied(Os 5) 라 kind 는 둘 다 받는다(운영 결과는 같은 Read).
    use std::io::ErrorKind::{InvalidInput, PermissionDenied};
    assert!(
        matches!(&r, Err(ImageError::Read { source, .. }) if matches!(source.kind(), InvalidInput | PermissionDenied)),
        "{r:?}"
    );
}

/// `ai::run` 을 거쳐 가짜 서버로 한 번 실행한다(응답은 400, 본문만 본다). (사용자 오류, 받은 요청 원문).
fn send(provider: &str, attachments: Vec<Attachment>) -> (Result<String, AppError>, Vec<String>) {
    let server = FakeServer::start(vec![Step::status(400)]);
    let url = server.url("/");
    // 400 은 재시도 대상이 아니라 운영 시간 값 그대로 써도 바로 끝난다.
    let timing = Timing::PROD;
    let input = RunInput {
        provider: provider.to_owned(),
        stdin: PROMPT.to_owned(),
        schema: "{}".to_owned(),
        attachments,
        choice: model::normalize(provider, None, None),
        deadline: Duration::from_secs(10),
        cancel: Arc::new(AtomicBool::new(false)),
    };
    fn key(_: &str) -> Result<Option<String>, AppError> {
        Ok(Some("sk-test-p13b".to_owned()))
    }
    let route = Route {
        url: Some(&url),
        timing,
    };
    let got = run_with(&input, &|_| None, &Http { key, route });
    (got.map_err(|e| e.app_error()), server.requests())
}

fn request_body(raw: &str) -> &[u8] {
    raw.split_once("\r\n\r\n")
        .map_or(&[], |(_, b)| b.as_bytes())
}

/// T12.14: 키 연결 3사는 첨부를 방언 이미지 조각으로 요청 본문에 싣는다.
#[test]
fn http_run_sends_image_part_for_key_connections() {
    let dir = TempDir::new("http-send");
    let bytes = png(10, 10, 1);
    let data = base64(&bytes);
    let cases = [
        ("anthropic", "/messages/0/content/0/source/data"),
        ("openai", "/input/0/content/1/image_url"),
        ("google", "/contents/0/parts/0/inline_data/data"),
    ];
    for (provider, pointer) in cases {
        let want = match provider {
            "openai" => format!("data:image/png;base64,{data}"),
            _ => data.clone(),
        };
        let (_, requests) = send(provider, vec![dir.put("photo.png", &bytes)]);
        assert_eq!(requests.len(), 1, "{provider}");
        let got = user_content(request_body(&requests[0]), pointer);
        assert_eq!(got, json!(want), "{provider}");
    }
}

/// spec F12 예외: 한도 초과는 E_FILE_SIZE(원래 이름·10진 MB), 픽셀 초과는 E_IMAGE_PIXELS(원래 이름·만 단위),
/// 깨진 첨부는 E_FILE_BROKEN, 모두 요청 0회.
#[test]
fn http_run_rejects_oversized_and_broken_attachments_without_request() {
    let dir = TempDir::new("http-reject");
    let image_max = popeditor_core::limits::get().anthropic_image_max_base64_bytes;
    let mut big = heavy(&dir, "a1.png");
    big.name = "여름 포스터.png".to_owned();
    let mut huge = dir.put("huge.jpg", &jpeg(8000, 6000));
    huge.name = "큰 사진.jpg".to_owned();
    let bad = dir.put("bad.png", b"not a png");
    let limit = mb(image_max).to_string();
    let size = [("file", "여름 포스터.png"), ("limit", &limit)];
    let pixels = [("file", "큰 사진.jpg"), ("limit", "40000000")];
    let broken = [("file", "bad.png")];
    let cases = [
        (big, AppError::new(ErrorCode::FileSize, &size)),
        (huge, AppError::new(ErrorCode::ImagePixels, &pixels)),
        (bad, AppError::new(ErrorCode::FileBroken, &broken)),
    ];
    for (attachment, want) in cases {
        let (got, requests) = send("anthropic", vec![attachment]);
        assert_eq!(got, Err(want));
        assert_eq!(requests.len(), 0);
    }
}
