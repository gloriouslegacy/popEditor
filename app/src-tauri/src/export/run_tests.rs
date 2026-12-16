// export::run 시험: 4형식 쓰기(T9.1·T9.3·T9.7)·타일·묶음 충돌 번호(T9.4·T9.5)·이름 길이(T9.9)·PDF 페이지 상한(T9.6)·
// 부분 실패·윤곽선 경고·오류 매핑·인자 검사·기본 폴더 생성·측정 줄에 경로 없음.
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Cursor};
use std::path::PathBuf;
use std::sync::Arc;

use popeditor_core::{Design, ProjectMeta};
use popeditor_render::encode::EncodeError;
use popeditor_render::pdf::PdfError;
use popeditor_render::raster::RasterError;
use popeditor_render::FontKey;
use serde_json::{json, Value};

use super::*;
use crate::export::exporter::DrawError;

const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const PNG: &[u8] = include_bytes!("../../tests/fixtures/product.png");
const TODAY: &str = "20261216";
const STEM: &str = "새 프로젝트_본관 1F 세로_1";
const SIZE: (u32, u32) = (216, 384);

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
    /// 아직 없는 출력 폴더(기본 폴더처럼 run 이 만든다).
    out: PathBuf,
}

/// basic.json 시안을 `size` 캔버스로, 프리셋은 `edit` 를 적용해 프로젝트 하나를 만든다(첫 이미지 자산 포함).
fn project(name: &str, size: (u32, u32), edit: impl FnOnce(&mut Value)) -> Project {
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("popeditor-export-run-{pid}-{name}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clear stale test dir");
    }
    fs::create_dir_all(&dir).expect("create test dir");
    let mut meta: Value = serde_json::from_str(MINIMAL).unwrap();
    meta["preset"]["w"] = json!(size.0);
    meta["preset"]["h"] = json!(size.1);
    edit(&mut meta);
    let mut design: Value = serde_json::from_str(DESIGN).unwrap();
    design["canvas"]["w"] = json!(size.0);
    design["canvas"]["h"] = json!(size.1);
    let src = design["elements"][0]["src"].as_str().unwrap().to_owned();
    let meta: ProjectMeta = serde_json::from_value(meta).unwrap();
    let design: Design = serde_json::from_value(design).unwrap();
    let projects = ProjectStore::new(&dir);
    let id = projects.create(meta, &design, &[], &[]).unwrap().id;
    let assets = dir.join("projects").join(&id).join("assets");
    fs::write(assets.join(src), PNG).unwrap();
    Project {
        fonts: FontStore::new(&dir),
        out: dir.join("out").join("popEditor"),
        _tmp: TempDir(dir),
        projects,
        id,
    }
}

fn req(p: &Project, formats: &[OutputFormat], dpi: u32) -> Request {
    Request {
        project_id: p.id.clone(),
        formats: formats.to_vec(),
        dpi,
        jpg_quality: 90,
    }
}

fn run_of(p: &Project, r: &Request) -> Result<Option<ExportDone>, AppError> {
    run(&p.projects, &p.fonts, &p.out, r, TODAY)
}

fn gathered(p: &Project) -> Inputs {
    inputs::gather(&p.projects, &p.fonts, &p.id)
        .unwrap()
        .unwrap()
}

fn names(done: &ExportDone) -> Vec<&str> {
    done.files.iter().map(|f| f.name.as_str()).collect()
}

fn with_stem(stem: &str, tails: &[&str]) -> Vec<String> {
    tails.iter().map(|t| format!("{stem}{t}")).collect()
}

fn read(p: &Project, name: &str) -> Vec<u8> {
    fs::read(p.out.join(name)).unwrap()
}

/// PDF 로 파싱한 첫 페이지 크기(pt).
fn pdf_page(bytes: Vec<u8>) -> (f32, f32) {
    let pdf = hayro::hayro_syntax::Pdf::new(Arc::new(bytes)).expect("parse as pdf");
    let dims = pdf.pages().first().expect("one page").render_dimensions();
    dims
}

#[test]
fn t9_1_t9_3_t9_7_writes_four_formats_into_created_folder() {
    let p = project("four", SIZE, |_| {});
    assert!(!p.out.exists());
    let all = [
        OutputFormat::Png,
        OutputFormat::Jpg,
        OutputFormat::Pdf,
        OutputFormat::Ai,
    ];
    let done = run_of(&p, &req(&p, &all, 144)).unwrap().expect("found");
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert_eq!(
        names(&done),
        with_stem(STEM, &[".png", ".jpg", ".pdf", ".ai"])
    );
    for f in &done.files {
        assert_eq!(f.bytes, fs::metadata(p.out.join(&f.name)).unwrap().len());
    }
    let png = png::Decoder::new(Cursor::new(read(&p, &format!("{STEM}.png"))));
    let png = png.read_info().expect("decode png");
    assert_eq!((png.info().width, png.info().height), SIZE);
    assert!(png.info().srgb.is_some(), "sRGB chunk");
    let jpg = read(&p, &format!("{STEM}.jpg"));
    let dim = imagesize::blob_size(&jpg).expect("jpg header");
    assert_eq!(
        (jpg[0], jpg[1], dim.width, dim.height),
        (0xFF, 0xD8, 216, 384)
    );
    let (pdf, ai) = (
        read(&p, &format!("{STEM}.pdf")),
        read(&p, &format!("{STEM}.ai")),
    );
    assert_eq!(pdf, ai);
    assert_eq!(pdf_page(pdf), (108.0, 192.0));
    assert_eq!(pdf_page(ai), (108.0, 192.0));
}

#[test]
fn measurement_line_has_counts_but_no_path_or_name() {
    let p = project("summary", SIZE, |_| {});
    let done = run_of(&p, &req(&p, &[OutputFormat::Pdf], 72))
        .unwrap()
        .unwrap();
    let line = done.summary();
    assert!(line.starts_with("files=1 failed=0 bytes="), "{line}");
    let out = p.out.to_string_lossy();
    for bad in [&*out, "popEditor", "/", STEM] {
        assert!(!line.contains(bad), "{line} has {bad}");
    }
}

#[test]
fn t9_4_grid_tiles_share_the_bundle_number() {
    let p = project("tiles", SIZE, |m| {
        m["preset"]["grid"] = json!({ "cols": 2, "rows": 2 });
    });
    let formats = [OutputFormat::Png, OutputFormat::Pdf];
    let done = run_of(&p, &req(&p, &formats, 72)).unwrap().unwrap();
    let tails = [
        ".png",
        "_r1c1.png",
        "_r1c2.png",
        "_r2c1.png",
        "_r2c2.png",
        ".pdf",
    ];
    assert_eq!(names(&done), with_stem(STEM, &tails));
    let tile = png::Decoder::new(Cursor::new(read(&p, &format!("{STEM}_r2c2.png"))));
    let tile = tile.read_info().unwrap();
    assert_eq!((tile.info().width, tile.info().height), (108, 192));
}

#[test]
fn t9_5_existing_name_moves_the_whole_bundle_to_the_next_number() {
    let p = project("collide", SIZE, |_| {});
    fs::create_dir_all(&p.out).unwrap();
    fs::write(p.out.join(format!("{STEM}.pdf")), b"keep").unwrap();
    let formats = [OutputFormat::Png, OutputFormat::Pdf];
    let done = run_of(&p, &req(&p, &formats, 72)).unwrap().unwrap();
    let stem2 = STEM.replace("_1", "_2");
    assert_eq!(names(&done), with_stem(&stem2, &[".png", ".pdf"]));
    assert_eq!(read(&p, &format!("{STEM}.pdf")), b"keep");
    assert!(!p.out.join(format!("{STEM}.png")).exists());
}

#[test]
fn collision_while_writing_stops_the_attempt_and_removed_files_burn_the_number() {
    let p = project("race", SIZE, |_| {});
    fs::create_dir_all(&p.out).unwrap();
    fs::write(p.out.join("b.pdf"), b"other").unwrap();
    let inputs = gathered(&p);
    let drawers = Drawers::new(&inputs, (1, 1), 72, None);
    let set: Vec<ExportFile> = [OutputFormat::Png, OutputFormat::Pdf]
        .iter()
        .flat_map(|&f| exporter::files(f, (1, 1)))
        .collect();
    let names = ["a.png".to_owned(), "b.pdf".to_owned()];
    let written = write_set(&set, &names, &drawers, &p.out, &p.id).unwrap_err();
    assert_eq!(written, ["a.png"]);
    discard(&p.out, &written);
    assert!(!p.out.join("a.png").exists());
    assert_eq!(read(&p, "b.pdf"), b"other");
    let ctx = FileNameCtx {
        project: "p",
        preset: "q",
        date: TODAY,
        n: 1,
    };
    let burned = HashSet::from(["p_1.png".to_owned()]);
    let next = bundle_names(&set, "{project}_{n}", &ctx, &p.out, &burned).unwrap();
    assert_eq!(next, ["p_2.png", "p_2.pdf"]);
}

#[test]
fn t9_9_name_too_long_stops_before_any_write() {
    let long = project("long", SIZE, |m| {
        m["name"] = json!("a".repeat(60));
        m["preset"]["fileNamePattern"] = json!("{project}{project}{preset}");
    });
    let err = run_of(&long, &req(&long, &[OutputFormat::Png], 72)).unwrap_err();
    assert_eq!(err, AppError::new(ErrorCode::NameTooLong, &[]));
    assert!(!long.out.exists());
}

/// 120자 안이지만 한글이라 255바이트를 넘는 이름 — Unix 이름 한도(Windows 는 UTF-16 단위라 안 넘음).
#[cfg(unix)]
#[test]
fn t9_9_name_over_255_bytes_is_name_too_long() {
    let p = project("bytes", SIZE, |m| {
        m["name"] = json!("가".repeat(60));
        m["preset"]["name"] = json!("나".repeat(40));
    });
    let err = run_of(&p, &req(&p, &[OutputFormat::Png], 72)).unwrap_err();
    assert_eq!(err, AppError::new(ErrorCode::NameTooLong, &[]));
    assert!(!p.out.exists());
}

#[test]
fn t9_6_pdf_page_over_limit_is_rejected_before_any_write() {
    let p = project("huge", (16384, 16), |_| {});
    let formats = [OutputFormat::Png, OutputFormat::Pdf];
    let err = run_of(&p, &req(&p, &formats, 72)).unwrap_err();
    let max = popeditor_core::limits::get().dpi_max;
    assert_eq!(err, range_error("L_FIELD_DPI", 82, max));
    assert!(!p.out.exists());
}

#[test]
fn one_format_failing_keeps_writing_the_others() {
    let p = project("partial", SIZE, |_| {});
    let mut inputs = gathered(&p);
    inputs.scene.items[1].matrix.a = f32::NAN;
    let formats = [OutputFormat::Pdf, OutputFormat::Png];
    let r = req(&p, &formats, 72);
    let done = export(&inputs, &r, (72, None), &p.out, TODAY).unwrap();
    assert_eq!(names(&done), with_stem(STEM, &[".png"]));
    let json = serde_json::to_value(&done.failures).unwrap();
    assert_eq!(json[0]["format"], "pdf");
    assert_eq!(json[0]["error"]["code"], "E_SAVE");
    assert_eq!(json[0]["error"]["params"]["path"], format!("{STEM}.pdf"));
    assert!(!p.out.join(format!("{STEM}.pdf")).exists());
}

#[test]
fn restricted_font_in_pdf_warns_outlined_once_per_family() {
    let p = project("outlined", SIZE, |_| {});
    let mut inputs = gathered(&p);
    for f in &mut inputs.fonts {
        f.embeddable = false;
    }
    let r = req(&p, &[OutputFormat::Pdf], 72);
    let done = export(&inputs, &r, (72, None), &p.out, TODAY).unwrap();
    let outlined = Notice {
        code: "W_FONT_OUTLINED",
        params: BTreeMap::from([("font", "Pretendard".to_owned())]),
    };
    assert_eq!(done.warnings, [outlined]);
    assert_eq!(names(&done), with_stem(STEM, &[".pdf"]));
}

/// 읽기 전용 폴더: PDF 는 그렸지만 쓰지 못함 → 윤곽선 경고 없음, 실패 로그 줄에 파일·폴더 이름 없음.
#[cfg(unix)]
#[test]
fn unwritten_pdf_has_no_outlined_warning_and_failure_log_has_no_names() {
    use std::os::unix::fs::PermissionsExt;
    let p = project("readonly", SIZE, |_| {});
    let mut inputs = gathered(&p);
    for f in &mut inputs.fonts {
        f.embeddable = false;
    }
    fs::create_dir_all(&p.out).unwrap();
    fs::set_permissions(&p.out, fs::Permissions::from_mode(0o555)).unwrap();
    let r = req(&p, &[OutputFormat::Pdf], 72);
    let done = export(&inputs, &r, (72, None), &p.out, TODAY);
    fs::set_permissions(&p.out, fs::Permissions::from_mode(0o755)).unwrap();
    let done = done.unwrap();
    assert!(done.files.is_empty());
    assert!(done.warnings.is_empty(), "{:?}", done.warnings);
    let (level, line) = failure_line(&done.failures).expect("one failure");
    assert_eq!(level, log::Level::Error);
    assert!(line.contains("code=E_SAVE"), "{line}");
    let out = p.out.to_string_lossy();
    for bad in [STEM, ".pdf", "popEditor", &*out] {
        assert!(!line.contains(bad), "{line} has {bad}");
    }
}

#[test]
fn missing_project_is_none() {
    let p = project("missing", SIZE, |_| {});
    let mut r = req(&p, &[OutputFormat::Png], 72);
    r.project_id = "ffffffffffffffff".into();
    assert!(run_of(&p, &r).unwrap().is_none());
}

#[test]
fn args_are_checked_at_entry() {
    let p = project("args", SIZE, |_| {});
    let l = popeditor_core::limits::get();
    let field = ("field", "L_FIELD_OUTPUTS");
    let check = |formats: &[OutputFormat], dpi, q| {
        let mut r = req(&p, formats, dpi);
        r.jpg_quality = q;
        check_args(&r)
    };
    let (png, jpg) = (OutputFormat::Png, OutputFormat::Jpg);
    assert_eq!(
        check(&[], 72, 90),
        Err(AppError::new(ErrorCode::Required, &[field]))
    );
    let dup = AppError::new(ErrorCode::Format, &[field, ("example", "png, pdf")]);
    assert_eq!(check(&[png, png], 72, 90), Err(dup));
    let dpi = range_error("L_FIELD_DPI", l.dpi_min, l.dpi_max);
    assert_eq!(check(&[png], l.dpi_min - 1, 90), Err(dpi.clone()));
    assert_eq!(check(&[png], l.dpi_max + 1, 90), Err(dpi));
    let q = range_error("L_FIELD_JPG_QUALITY", l.jpg_quality_min, l.jpg_quality_max);
    assert_eq!(check(&[jpg], 72, 49), Err(q));
    assert_eq!(check(&[png], 72, 0), Ok((72, None)));
    assert_eq!(check(&[png, jpg], 600, 100), Ok((600, Some(100))));
}

#[test]
fn draw_errors_map_to_existing_codes() {
    let key = FontKey {
        family: "Restricted".into(),
        weight: 400,
    };
    let src = "ab.svg".to_owned();
    let asset = AppError::new(
        ErrorCode::FileBroken,
        &[("file", "projects/p1/assets/ab.svg")],
    );
    let font = AppError::new(ErrorCode::FileBroken, &[("file", "Restricted")]);
    let save = AppError::new(ErrorCode::Save, &[("path", "x.pdf")]);
    let cases = [
        (DrawError::Pdf(PdfError::Svg { src: src.clone() }), &asset),
        (
            DrawError::Pdf(PdfError::BrokenImage { src: src.clone() }),
            &asset,
        ),
        (
            DrawError::Raster(RasterError::NoImage { src: src.clone() }),
            &asset,
        ),
        (
            DrawError::Encode(EncodeError::Raster(RasterError::BrokenImage { src })),
            &asset,
        ),
        (
            DrawError::Pdf(PdfError::BadCluster { font: key.clone() }),
            &font,
        ),
        (DrawError::Raster(RasterError::BrokenFont(key)), &font),
        (
            DrawError::Pdf(PdfError::BadSize {
                width: 0,
                height: 0,
            }),
            &save,
        ),
        (
            DrawError::Encode(EncodeError::Io(io::Error::other("disk"))),
            &save,
        ),
        (DrawError::Panic, &save),
    ];
    for (e, want) in cases {
        let got = exporter::app_error(&e, "p1", "x.pdf");
        assert_eq!(&got, want, "{e:?}");
        assert_eq!(got.level(), log::Level::Error, "{e:?}");
        assert!(got
            .cause()
            .is_some_and(|c| c.starts_with("export draw err=")));
    }
}
