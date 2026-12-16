// export::run: export_run 본체(F9) — 인자 검사 → 준비물(inputs::gather) → PDF 페이지 상한 → 묶음 이름(core export_names,
// 한 번의 내보내기는 같은 충돌 번호)·경로 한도(platform) → 폴더 만들기 → 형식마다 출력기 → 새 파일 쓰기(storage write_new).
// 인자·이름·경로 오류는 아무것도 쓰기 전에 전체 거부, 그리기·쓰기 실패는 그 형식만 실패 목록에 넣고 다른 형식은 쓴다.
// 쓰는 중 같은 이름이 생기면(AlreadyExists) 이번 시도에 쓴 파일을 지우고 다음 번호로 묶음 전체를 다시 쓴다.
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;

use popeditor_core::filename::FileNameCtx;
use popeditor_core::{export_names, DesignWarning, ExportFile, InvalidKind, OutputFormat};
use popeditor_render::pdf::Pdf;

use super::exporter::{self, Drawers, Exporter};
use super::inputs::{self, ExportWarning, Inputs};
use super::{ExportDone, Failure, Notice, SavedFile};
use crate::error::{AppError, ErrorCode};
use crate::fonts::FontStore;
use crate::platform::{self, PathLimit};
use crate::projects::ProjectStore;
use crate::storage;

/// 인치당 mm × 10(core preset_warnings·render pdf 와 같은 정수 식).
const MM_PER_INCH_X10: u64 = 254;

pub(super) struct Request {
    pub(super) project_id: String,
    pub(super) formats: Vec<OutputFormat>,
    pub(super) dpi: u32,
    /// JPG 를 고르지 않았으면 검사하지 않는다(화면이 그 칸을 끈다).
    pub(super) jpg_quality: u32,
}

/// 없거나 형식 밖 id = None. `today` = `YYYYMMDD`.
pub(super) fn run(
    projects: &ProjectStore,
    fonts: &FontStore,
    dir: &Path,
    req: &Request,
    today: &str,
) -> Result<Option<ExportDone>, AppError> {
    let checked = check_args(req)?;
    let Some(inputs) = inputs::gather(projects, fonts, &req.project_id)? else {
        return Ok(None);
    };
    export(&inputs, req, checked, dir, today).map(Some)
}

fn export(
    inputs: &Inputs,
    req: &Request,
    (dpi, jpg_quality): (u16, Option<u8>),
    dir: &Path,
    today: &str,
) -> Result<ExportDone, AppError> {
    if req.formats.iter().any(vector) {
        check_page((inputs.scene.width, inputs.scene.height), dpi)?;
    }
    let preset = &inputs.meta.preset;
    let grid = (preset.grid.cols, preset.grid.rows);
    let set: Vec<ExportFile> = req
        .formats
        .iter()
        .flat_map(|&f| exporter::files(f, grid))
        .collect();
    let ctx = FileNameCtx {
        project: &inputs.meta.name,
        preset: &preset.name,
        date: today,
        n: 1,
    };
    let rule = &preset.file_name_pattern;
    let mut burned = HashSet::new();
    let mut names = bundle_names(&set, rule, &ctx, dir, &burned)?;
    fs::create_dir_all(dir)
        .map_err(|e| save_error(dir).with_cause(format_args!("export dir create err={e}")))?;
    let drawers = Drawers::new(inputs, grid, dpi, jpg_quality);
    let (files, failures) = loop {
        match write_set(&set, &names, &drawers, dir, &req.project_id) {
            Ok(done) => break done,
            Err(written) => {
                discard(dir, &written);
                burned.extend(names);
                names = bundle_names(&set, rule, &ctx, dir, &burned)?;
            }
        }
    };
    Ok(done(inputs, &drawers, &req.formats, files, failures))
}

fn vector(f: &OutputFormat) -> bool {
    matches!(f, OutputFormat::Pdf | OutputFormat::Ai)
}

/// 실패 로그 한 줄 + 결과·경고. 윤곽선 경고는 PDF·.ai 를 하나라도 썼을 때만.
fn done(
    inputs: &Inputs,
    drawers: &Drawers,
    formats: &[OutputFormat],
    files: Vec<SavedFile>,
    failures: Vec<Failure>,
) -> ExportDone {
    if let Some((level, line)) = failure_line(&failures) {
        log::log!(target: "export", level, "{line}");
    }
    let wrote_pdf = formats.iter().any(|f| vector(f) && !failed(&failures, *f));
    let pdf = drawers.pdf_done().filter(|_| wrote_pdf);
    let (design_warnings, warnings) = warnings(inputs, pdf);
    ExportDone {
        files,
        failures,
        design_warnings,
        warnings,
    }
}

/// 형식이 있고 겹치지 않음, DPI·(JPG 를 고르면) 품질이 limits 범위 안.
fn check_args(req: &Request) -> Result<(u16, Option<u8>), AppError> {
    let l = popeditor_core::limits::get();
    let field = ("field", "L_FIELD_OUTPUTS");
    if req.formats.is_empty() {
        return Err(AppError::new(ErrorCode::Required, &[field]).with_cause("no export format"));
    }
    let f = &req.formats;
    if (1..f.len()).any(|i| f[..i].contains(&f[i])) {
        let err = AppError::new(ErrorCode::Format, &[field, ("example", "png, pdf")]);
        return Err(err.with_cause("duplicate export format"));
    }
    let dpi = in_range(req.dpi, l.dpi_min, l.dpi_max, "L_FIELD_DPI")?;
    let jpg_quality = f
        .contains(&OutputFormat::Jpg)
        .then(|| {
            let (min, max) = (l.jpg_quality_min.into(), l.jpg_quality_max.into());
            in_range(req.jpg_quality, min, max, "L_FIELD_JPG_QUALITY")
        })
        .transpose()?;
    Ok((dpi, jpg_quality))
}

fn in_range<T: TryFrom<u32>>(v: u32, min: u32, max: u32, field: &str) -> Result<T, AppError> {
    (min..=max)
        .contains(&v)
        .then(|| T::try_from(v).ok())
        .flatten()
        .ok_or_else(|| range_error(field, min, max).with_cause("export arg out of range"))
}

fn range_error(field: &str, min: impl ToString, max: impl ToString) -> AppError {
    let (min, max) = (min.to_string(), max.to_string());
    AppError::new(
        ErrorCode::Range,
        &[("field", field), ("min", &min), ("max", &max)],
    )
}

/// PDF·.ai 페이지 긴 변 > `pdfPageMaxMm` 이면 E_RANGE(DPI, 최소 = 상한 안에 드는 DPI). 화면은 그 형식을 끄므로 직접 호출만 닿는다.
fn check_page((w, h): (u32, u32), dpi: u16) -> Result<(), AppError> {
    let l = popeditor_core::limits::get();
    let side_x10 = u64::from(w.max(h)) * MM_PER_INCH_X10;
    let max_x10 = u64::from(l.pdf_page_max_mm) * 10;
    if side_x10 <= max_x10 * u64::from(dpi) {
        return Ok(());
    }
    let min_dpi = side_x10.div_ceil(max_x10);
    Err(range_error("L_FIELD_DPI", min_dpi, l.dpi_max)
        .with_cause(format_args!("pdf page too large dpi={dpi}")))
}

/// 묶음 이름 + 경로 한도. 있는지 확인은 폴더를 직접 보고(읽기 오류는 E_SAVE, 있음으로 돌리지 않음), `burned` 는 앞 시도의 이름.
fn bundle_names(
    set: &[ExportFile],
    rule: &str,
    ctx: &FileNameCtx,
    dir: &Path,
    burned: &HashSet<String>,
) -> Result<Vec<String>, AppError> {
    let mut read_err = None;
    let names = export_names(set, rule, ctx, |name| {
        burned.contains(name)
            || match fs::symlink_metadata(dir.join(name)) {
                Ok(_) => true,
                Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                Err(e) => {
                    read_err.get_or_insert(e);
                    false
                }
            }
    });
    if let Some(e) = read_err {
        return Err(save_error(dir).with_cause(format_args!("export name check err={e}")));
    }
    let names = names.map_err(|kind| name_error(kind, dir))?;
    for name in &names {
        platform::check_output_path(&dir.join(name)).map_err(|limit| {
            let code = match limit {
                PathLimit::Name => ErrorCode::NameTooLong,
                PathLimit::Path => ErrorCode::PathTooLong,
            };
            AppError::new(code, &[]).with_cause(format_args!(
                "export path limit={limit:?} name_bytes={}",
                name.len()
            ))
        })?;
    }
    Ok(names)
}

/// 이름 규칙 오류. 120자 초과는 OS 와 무관하게 E_NAME_TOO_LONG(F9 메인 결정), 번호를 다 쓰면 E_SAVE.
fn name_error(kind: InvalidKind, dir: &Path) -> AppError {
    let err = match &kind {
        InvalidKind::NameTooLong => AppError::new(ErrorCode::NameTooLong, &[]),
        InvalidKind::Token { name } => {
            AppError::new(ErrorCode::Token, &[("token", &format!("{{{name}}}"))])
        }
        InvalidKind::TooMany => save_error(dir),
        _ => AppError::new(ErrorCode::Filename, &[]),
    };
    err.with_cause(format_args!("export names err={kind:?}"))
}

/// 폴더 단위 E_SAVE — params 는 폴더 이름만(전체 경로 금지).
fn save_error(dir: &Path) -> AppError {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    AppError::new(ErrorCode::Save, &[("path", &name)])
}

/// 묶음을 차례로 쓴다. 실패한 형식의 남은 파일은 건너뛴다. Err = 쓰는 중 같은 이름이 생김(이번 시도에 쓴 이름).
fn write_set(
    set: &[ExportFile],
    names: &[String],
    drawers: &Drawers,
    dir: &Path,
    id: &str,
) -> Result<(Vec<SavedFile>, Vec<Failure>), Vec<String>> {
    let mut files: Vec<SavedFile> = Vec::new();
    let mut failures: Vec<Failure> = Vec::new();
    for (file, name) in set.iter().zip(names) {
        if failed(&failures, file.format) {
            continue;
        }
        let written = drawers
            .get(file.format)
            .map_err(|e| exporter::app_error(e, id, name))
            .and_then(|ex| write_file(dir, name, &*ex, file.tile, id));
        match written {
            Ok(Some(bytes)) => files.push(SavedFile {
                name: name.clone(),
                bytes,
            }),
            Ok(None) => return Err(files.into_iter().map(|f| f.name).collect()),
            Err(error) => failures.push(Failure {
                format: file.format,
                error,
            }),
        }
    }
    Ok((files, failures))
}

fn failed(failures: &[Failure], format: OutputFormat) -> bool {
    failures.iter().any(|f| f.format == format)
}

/// 파일 하나. Ok(None) = 같은 이름이 이미 있음(덮어쓰지 않음).
fn write_file(
    dir: &Path,
    name: &str,
    ex: &dyn Exporter,
    tile: Option<(u32, u32)>,
    id: &str,
) -> Result<Option<u64>, AppError> {
    let mut drawn = None;
    let written = storage::write_new(dir, name, |out| {
        ex.write(tile, out).map_err(|e| {
            drawn = Some(e);
            io::Error::other("export draw failed")
        })
    });
    match (written, drawn) {
        (Ok(bytes), _) => Ok(Some(bytes)),
        (Err(_), Some(e)) => Err(exporter::app_error(&e, id, name)),
        (Err(e), None) if e.kind() == io::ErrorKind::AlreadyExists => Ok(None),
        (Err(e), None) => Err(AppError::new(ErrorCode::Save, &[("path", name)])
            .with_cause(format_args!("export write err={e}"))),
    }
}

/// 충돌로 멈춘 시도에서 이번에 만든 파일을 지운다(자동 복구라 WARN 한 줄).
fn discard(dir: &Path, written: &[String]) {
    let kept: Vec<io::Error> = written
        .iter()
        .filter_map(|name| fs::remove_file(dir.join(name)).err())
        .collect();
    log::warn!(target: "export", "name taken while writing, retry next number removed={} kept={} err={:?}",
        written.len() - kept.len(), kept.len(), kept.first().map(io::Error::kind));
}

/// 형식별 실패를 한 줄로(D6-1 종단 — 결과는 Ok 라 명령 종단 줄에는 개수만 남는다).
/// 실패 없으면 None. 코드·원인만 싣는다(params 의 출력 파일 이름은 로그에 남기지 않음).
fn failure_line(failures: &[Failure]) -> Option<(log::Level, String)> {
    let level = failures.iter().map(|f| f.error.level()).min()?;
    let all: Vec<String> = failures
        .iter()
        .map(|f| format!("format={:?} {}", f.format, f.error.for_log_code()))
        .collect();
    Some((level, format!("run partial failure {}", all.join(" ; "))))
}

/// 시안 경고는 그대로, 폰트 대체·SVG 글자·윤곽선(PDF 를 그렸을 때, 패밀리마다 한 번)은 문구 키로.
fn warnings(inputs: &Inputs, pdf: Option<&Pdf>) -> (Vec<DesignWarning>, Vec<Notice>) {
    let notice = |code, font: Option<&str>| Notice {
        code,
        params: font.map(|f| ("font", f.to_owned())).into_iter().collect(),
    };
    let mut design = Vec::new();
    let mut notices = Vec::new();
    for w in &inputs.warnings {
        match w {
            ExportWarning::Design(d) => design.push(d.clone()),
            ExportWarning::FontFallback { font } => {
                notices.push(notice("W_FONT_FALLBACK", Some(font.as_str())))
            }
            ExportWarning::SvgTextFont => notices.push(notice("W_SVG_TEXT_FONT", None)),
        }
    }
    let mut outlined: Vec<&str> = Vec::new();
    for k in pdf.map(|p| &p.outlined[..]).unwrap_or_default() {
        if !outlined.contains(&k.family.as_str()) {
            outlined.push(&k.family);
        }
    }
    notices.extend(
        outlined
            .into_iter()
            .map(|f| notice("W_FONT_OUTLINED", Some(f))),
    );
    (design, notices)
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
