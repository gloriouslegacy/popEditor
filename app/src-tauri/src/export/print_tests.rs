// export::print 시험(T9.10 백엔드): 캔버스 px 그대로의 PNG·mm·pHYs, 긴 변 상한 축소, 앞 그림 지우기(첨부 키는 남김), 없는 프로젝트,
// 키 = popasset tmp 규칙, export_run 과 같은 차례, 그리기 오류 로그에 데이터 폴더 경로 없음.
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use popeditor_core::{Design, ProjectMeta};
use serde_json::{json, Value};

use super::*;
use crate::assets::TmpAssets;

const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const PNG: &[u8] = include_bytes!("../../tests/fixtures/product.png");

struct Data {
    dir: PathBuf,
    projects: ProjectStore,
    fonts: FontStore,
}

impl Drop for Data {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.dir) {
            eprintln!("test dir cleanup failed {}: {e}", self.dir.display());
        }
    }
}

fn data(name: &str) -> Data {
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("popeditor-export-print-{pid}-{name}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clear stale test dir");
    }
    fs::create_dir_all(&dir).expect("create test dir");
    Data {
        projects: ProjectStore::new(&dir),
        fonts: FontStore::new(&dir),
        dir,
    }
}

/// basic.json 시안을 `size` 캔버스로 하는 프로젝트(첫 이미지 자산 포함). 프리셋 DPI 는 minimal.json 의 72.
fn add(d: &Data, size: (u32, u32)) -> String {
    let mut meta: Value = serde_json::from_str(MINIMAL).unwrap();
    meta["preset"]["w"] = json!(size.0);
    meta["preset"]["h"] = json!(size.1);
    let mut design: Value = serde_json::from_str(DESIGN).unwrap();
    design["canvas"]["w"] = json!(size.0);
    design["canvas"]["h"] = json!(size.1);
    let src = design["elements"][0]["src"].as_str().unwrap().to_owned();
    let meta: ProjectMeta = serde_json::from_value(meta).unwrap();
    let design: Design = serde_json::from_value(design).unwrap();
    let id = d.projects.create(meta, &design, &[], &[]).unwrap().id;
    let assets = d.dir.join("projects").join(&id).join("assets");
    fs::write(assets.join(src), PNG).unwrap();
    id
}

fn make_in(
    d: &Data,
    id: &str,
    last: &mut Option<AssetKey>,
    attached: &dyn Fn(&str) -> bool,
) -> Result<Option<PrintImage>, AppError> {
    make(&d.projects, &d.fonts, (&d.dir, attached), id, last)
}

/// 첨부 없음으로 만든다.
fn made(d: &Data, id: &str, last: &mut Option<AssetKey>) -> PrintImage {
    make_in(d, id, last, &|_| false).unwrap().expect("found")
}

/// PNG pHYs(미터당 px) — encode 와 같은 식으로 DPI 에서 구한 값과 비교한다.
fn png_ppm(d: &Data, key: &str) -> png::PixelDimensions {
    let bytes = fs::read(tmp::tmp_assets_dir(&d.dir).join(key)).unwrap();
    let reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    reader.info().pixel_dims.expect("pHYs")
}

fn ppm_of(dpi: u32) -> u32 {
    (dpi * 10_000 + 127) / 254
}

/// tmp 자산 폴더의 파일 이름들(정렬).
fn tmp_files(d: &Data) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(tmp::tmp_assets_dir(&d.dir))
        .expect("read tmp assets")
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn png_size(d: &Data, key: &str) -> (usize, usize) {
    let bytes = fs::read(tmp::tmp_assets_dir(&d.dir).join(key)).unwrap();
    let size = imagesize::blob_size(&bytes).expect("png header");
    (size.width, size.height)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn t9_10_small_design_is_canvas_px_png_with_mm_from_preset_dpi() {
    let d = data("small");
    let id = add(&d, (216, 384));
    let img = made(&d, &id, &mut None);
    assert_eq!(png_size(&d, &img.key), (216, 384));
    let phys = png_ppm(&d, &img.key);
    assert_eq!((phys.xppu, phys.yppu), (ppm_of(72), ppm_of(72)));
    assert!(close(img.width_mm, 76.2), "{}", img.width_mm);
    assert!(
        close(img.height_mm, 384.0 / 72.0 * 25.4),
        "{}",
        img.height_mm
    );
    let json = serde_json::to_value(&img).unwrap();
    let keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    assert_eq!(keys, ["heightMm", "key", "widthMm"]);
}

#[test]
fn t9_10_long_side_over_limit_shrinks_keeping_ratio_and_mm_from_canvas() {
    let d = data("large");
    let id = add(&d, (16384, 64));
    assert_eq!(popeditor_core::limits::get().print_image_max_px, 8192);
    let img = made(&d, &id, &mut None);
    assert_eq!(png_size(&d, &img.key), (8192, 32));
    // 그림 속 DPI 도 같은 비율(72 × 8192 / 16384 = 36)로 줄어 실제 크기가 같다.
    let phys = png_ppm(&d, &img.key);
    assert_eq!((phys.xppu, phys.yppu), (ppm_of(36), ppm_of(36)));
    assert_eq!(phys.unit, png::Unit::Meter);
    assert!(
        close(img.width_mm, 16384.0 / 72.0 * 25.4),
        "{}",
        img.width_mm
    );
    assert_eq!(fit((16384, 16384), 8192), (8192, 8192));
    assert_eq!(fit((100, 16384), 8192), (50, 8192));
    assert_eq!(fit((16384, 1), 8192), (8192, 1));
    assert_eq!(fit((8192, 3), 8192), (8192, 3));
}

#[test]
fn t9_10_next_image_removes_the_previous_one() {
    let d = data("replace");
    let (a, b) = (add(&d, (216, 384)), add(&d, (384, 216)));
    let mut last = None;
    let first = made(&d, &a, &mut last);
    assert_eq!(tmp_files(&d), [first.key.as_str()]);
    let second = made(&d, &b, &mut last);
    assert_ne!(first.key, second.key);
    assert_eq!(tmp_files(&d), [second.key.as_str()]);
    let again = made(&d, &b, &mut last);
    assert_eq!(again.key, second.key);
    assert_eq!(tmp_files(&d), [second.key.as_str()]);
    // tmp 를 비운 뒤(앞 그림이 이미 없음)에도 새 그림은 만들어진다.
    tmp::clear_tmp(&d.dir).unwrap();
    let after = made(&d, &a, &mut last);
    assert_eq!(tmp_files(&d), [after.key]);
}

/// 앞 그림과 같은 바이트를 첨부로 가져왔으면(같은 키) 그 파일은 첨부가 쓰므로 지우지 않는다.
#[test]
fn previous_image_with_attachment_key_is_kept() {
    let d = data("attached");
    let (a, b) = (add(&d, (216, 384)), add(&d, (384, 216)));
    let attachments = TmpAssets::new(&d.dir);
    let mut last = None;
    let first = made(&d, &a, &mut last);
    let bytes = fs::read(tmp::tmp_assets_dir(&d.dir).join(&first.key)).unwrap();
    let key = attachments.import_for_test("print.png", &bytes);
    assert_eq!(key.as_deref(), Some(first.key.as_str()));
    let attached = |k: &str| attachments.get(k).is_some();
    let second = make_in(&d, &b, &mut last, &attached)
        .unwrap()
        .expect("found");
    let mut want = [first.key.as_str(), second.key.as_str()];
    want.sort();
    assert_eq!(tmp_files(&d), want);
}

#[test]
fn t9_10_missing_or_bad_project_is_none_and_writes_nothing() {
    let d = data("missing");
    for id in ["ffffffffffffffff", "../x", ""] {
        let got = make_in(&d, id, &mut None, &|_| false).unwrap();
        assert!(got.is_none(), "{id:?}");
    }
    assert!(!tmp::tmp_assets_dir(&d.dir).exists());
}

#[test]
fn t9_10_key_follows_popasset_tmp_rule() {
    let d = data("key");
    let id = add(&d, (216, 384));
    let img = made(&d, &id, &mut None);
    let (hash, ext) = img.key.split_once('.').expect("ext");
    assert_eq!(ext, "png");
    assert!(hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    let path = storage::resolve(&d.dir, "tmp", &img.key).expect("tmp area key");
    assert_eq!(path, tmp::tmp_assets_dir(&d.dir).join(&img.key));
}

#[test]
fn print_image_waits_for_the_export_run_turn() {
    let d = data("turn");
    let held = super::super::turn();
    let (projects, fonts, dir) = (&d.projects, &d.fonts, d.dir.as_path());
    thread::scope(|s| {
        let waiting = s.spawn(|| image(projects, fonts, dir, "ffffffffffffffff", &|_| false));
        thread::sleep(Duration::from_millis(200));
        assert!(!waiting.is_finished(), "print must wait for export_run");
        drop(held);
        assert!(waiting.join().unwrap().unwrap().is_none());
    });
}

#[test]
fn broken_asset_is_file_broken_and_log_piece_has_no_data_dir() {
    let d = data("broken");
    let id = add(&d, (216, 384));
    let assets = d.dir.join("projects").join(&id).join("assets");
    for entry in fs::read_dir(&assets).unwrap() {
        fs::remove_file(entry.unwrap().path()).unwrap();
    }
    let err = make_in(&d, &id, &mut None, &|_| false).expect_err("asset gone");
    let line = err.for_log_code().to_string();
    assert!(line.starts_with("code=E_FILE_BROKEN cause="), "{line}");
    assert!(!line.contains(&d.dir.display().to_string()), "{line}");
    assert!(!tmp::tmp_assets_dir(&d.dir).exists());
}
