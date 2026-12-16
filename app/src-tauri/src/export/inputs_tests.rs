use std::fs;
use std::path::PathBuf;

use popeditor_core::{Design, ProjectMeta};
use serde_json::{json, Value};

use super::*;

const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const PNG: &[u8] = include_bytes!("../../tests/fixtures/product.png");
const SVG_TEXT: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><text x="0" y="16">A</text></svg>"#;

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

struct Project {
    _tmp: TempDir,
    projects: ProjectStore,
    fonts: FontStore,
    id: String,
    assets: PathBuf,
}

fn key(c: char, ext: &str) -> String {
    format!("{}.{ext}", c.to_string().repeat(64))
}

/// basic.json 에 `edit` 를 적용한 시안으로 프로젝트 하나를 만든다(자산 파일은 시험이 직접 넣음).
fn project(name: &str, edit: impl FnOnce(&mut Vec<Value>)) -> Project {
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("popeditor-export-inputs-{pid}-{name}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clear stale test dir");
    }
    fs::create_dir_all(&dir).expect("create test dir");
    let mut design: Value = serde_json::from_str(DESIGN).unwrap();
    edit(design["elements"].as_array_mut().unwrap());
    let design: Design = serde_json::from_value(design).unwrap();
    let meta: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
    let projects = ProjectStore::new(&dir);
    let id = projects.create(meta, &design, &[], &[]).unwrap().id;
    let assets = dir.join("projects").join(&id).join("assets");
    Project {
        fonts: FontStore::new(&dir),
        _tmp: TempDir(dir),
        projects,
        id,
        assets,
    }
}

fn image(id: &str, src: &str) -> Value {
    json!({
        "id": id, "kind": "image", "x": 0, "y": 0, "w": 100, "h": 100, "rotation": 0.0,
        "src": src, "fit": "contain"
    })
}

fn gather_of(p: &Project) -> Result<Option<Inputs>, AppError> {
    gather(&p.projects, &p.fonts, &p.id)
}

/// 8×8 JPEG.
fn jpg() -> Vec<u8> {
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 90)
        .encode(&[200u8; 8 * 8 * 3], 8, 8, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    out
}

/// png(400×400) 두 요소 + jpg(8×8) 한 요소 프로젝트.
fn raster_project(name: &str) -> (Project, String, String) {
    let (png, jpg_key) = (key('a', "png"), key('e', "jpg"));
    let p = project(name, |els| {
        els[0]["src"] = json!(png);
        els[1]["src"] = json!(png);
        els.push(image("5eed5eef", &jpg_key));
    });
    fs::write(p.assets.join(&png), PNG).unwrap();
    fs::write(p.assets.join(&jpg_key), jpg()).unwrap();
    (p, png, jpg_key)
}

fn load_with(p: &Project, caps: (u64, u64)) -> Result<HashMap<String, ImageSrc>, AppError> {
    let design = read::open_for_export(&p.projects, &p.id)
        .unwrap()
        .unwrap()
        .design;
    load_images(&p.projects, &p.id, &design, caps).map(|(images, _)| images)
}

fn pixels_error(p: &Project, src: &str, limit: &str) -> AppError {
    let file = format!("projects/{}/assets/{src}", p.id);
    AppError::new(ErrorCode::ImagePixels, &[("file", &file), ("limit", limit)])
}

#[test]
fn images_decode_once_per_src_and_warnings_are_collected() {
    let (png, svg1, svg2, jpg_key) = (
        key('a', "png"),
        key('b', "svg"),
        key('c', "svg"),
        key('e', "jpg"),
    );
    let p = project("full", |els| {
        els[0]["src"] = json!(png);
        els[1]["src"] = json!(png);
        els[3]["font"]["family"] = json!("NoSuchFont");
        let mut extra = els[3].clone();
        extra["id"] = json!("0badf00d");
        extra["x"] = json!(100);
        extra["rotation"] = json!(0.0);
        els.extend([extra, image("5eed5eed", &svg1), image("5eed5eee", &svg2)]);
        els.push(image("5eed5eef", &jpg_key));
    });
    fs::write(p.assets.join(&png), PNG).unwrap();
    fs::write(p.assets.join(&svg1), SVG_TEXT).unwrap();
    fs::write(p.assets.join(&svg2), SVG_TEXT).unwrap();
    fs::write(p.assets.join(&jpg_key), jpg()).unwrap();
    let inputs = gather_of(&p).unwrap().expect("found");
    let mut srcs: Vec<&String> = inputs.images.keys().collect();
    srcs.sort();
    assert_eq!(srcs, [&png, &svg1, &svg2, &jpg_key]);
    assert!(matches!(&inputs.images[&png], ImageSrc::Raster(r) if r.width == 400));
    assert!(matches!(&inputs.images[&jpg_key], ImageSrc::Raster(r) if r.width == 8));
    assert!(matches!(&inputs.images[&svg1], ImageSrc::Svg(_)));
    let want = vec![
        ExportWarning::Design(DesignWarning::SafeMargin {
            id: "c0ffee01".into(),
        }),
        ExportWarning::FontFallback {
            font: "NoSuchFont".into(),
        },
        ExportWarning::SvgTextFont,
    ];
    assert_eq!(inputs.warnings, want);
    assert_eq!((inputs.scene.width, inputs.scene.height), (1080, 1920));
    assert_eq!(inputs.meta.preset.dpi, 72);
    let raster = inputs.raster_fonts();
    assert_eq!(raster.len(), inputs.fonts.len());
    assert!(raster
        .iter()
        .all(|(k, b)| k.family == "Pretendard" && !b.is_empty()));
    assert!(inputs.fonts.iter().all(|f| f.embeddable));
}

#[test]
fn present_fonts_and_no_svg_give_only_design_warnings() {
    let p = project("plain", |els| els[0]["src"] = Value::Null);
    let inputs = gather_of(&p).unwrap().expect("found");
    assert!(inputs.images.is_empty());
    let want = [ExportWarning::Design(DesignWarning::SafeMargin {
        id: "c0ffee01".into(),
    })];
    assert_eq!(inputs.warnings, want);
}

/// 패밀리는 있어도 글자 일부가 대체되면 화면과 같이 W_FONT_FALLBACK(패밀리 = 시안 값).
#[test]
fn partial_glyph_fallback_warns_with_element_family() {
    let p = project("partial", |els| {
        els[0]["src"] = Value::Null;
        els[2]["text"] = json!("봄 \u{1F600}");
    });
    let inputs = gather_of(&p).unwrap().expect("found");
    let fallback = ExportWarning::FontFallback {
        font: "Pretendard".into(),
    };
    let safe = ExportWarning::Design(DesignWarning::SafeMargin {
        id: "c0ffee01".into(),
    });
    assert_eq!(inputs.warnings, [safe, fallback]);
}

#[test]
fn image_pixels_over_each_or_total_is_rejected_before_decode() {
    let (p, png, jpg_key) = raster_project("pixels");
    assert_eq!(load_with(&p, (160_000, 160_064)).unwrap().len(), 2);
    let each = load_with(&p, (159_999, u64::MAX)).unwrap_err();
    assert_eq!(each, pixels_error(&p, &png, "159999"));
    let total = load_with(&p, (160_000, 160_063)).unwrap_err();
    assert_eq!(total, pixels_error(&p, &jpg_key, "160063"));
}

#[test]
fn broken_or_missing_asset_is_file_broken() {
    let png = key('d', "png");
    let p = project("broken", |els| els[0]["src"] = json!(png));
    let file = format!("projects/{}/assets/{png}", p.id);
    let want = AppError::new(ErrorCode::FileBroken, &[("file", &file)]);
    assert_eq!(gather_of(&p).unwrap_err(), want);
    fs::write(p.assets.join(&png), b"not a png").unwrap();
    assert_eq!(gather_of(&p).unwrap_err(), want);
}

#[test]
fn missing_or_bad_project_is_none() {
    let p = project("missing", |_| {});
    assert!(gather(&p.projects, &p.fonts, "ffffffffffffffff")
        .unwrap()
        .is_none());
    assert!(gather(&p.projects, &p.fonts, "../x").unwrap().is_none());
}
