// export::exporter: 형식별 출력기(baseline D4 V1, render.md R4). PNG·JPG 는 한 Raster 의 영역(전체·타일)을 encode 로
// 흘려 쓰고, PDF·.ai 는 한 번 만든 PDF 바이트를 그대로 쓴다. 그리기 오류 → E_ 코드는 [`app_error`] 한 곳.
use std::cell::OnceCell;
use std::io::Write;
use std::iter;
use std::thread;

use popeditor_core::{ExportFile, OutputFormat};
use popeditor_render::encode::{self, EncodeError};
use popeditor_render::pdf::{self, Pdf, PdfError, PdfFont};
use popeditor_render::raster::{Raster, RasterError, Region};
use popeditor_render::FontKey;

use super::inputs::Inputs;
use crate::error::{AppError, ErrorCode};

/// 파일 하나를 쓰는 출력기. `tile` = (행, 열) 1부터, None = 전체 그림.
pub(super) trait Exporter {
    fn write(&self, tile: Option<(u32, u32)>, out: &mut dyn Write) -> Result<(), DrawError>;
}

#[derive(Debug)]
pub(super) enum DrawError {
    Raster(RasterError),
    Encode(EncodeError),
    Pdf(PdfError),
    /// PDF 그리기 스레드가 패닉했다.
    Panic,
}

/// PNG(`jpg_quality` None)·JPG. `size` = 출력 px, `grid` = (열, 행).
struct Image<'r> {
    raster: &'r Raster<'r>,
    size: (u32, u32),
    grid: (u32, u32),
    dpi: u16,
    jpg_quality: Option<u8>,
}

impl Exporter for Image<'_> {
    fn write(&self, tile: Option<(u32, u32)>, out: &mut dyn Write) -> Result<(), DrawError> {
        let area = region(self.size, self.grid, tile);
        match self.jpg_quality {
            Some(q) => encode::jpg(self.raster, area, self.dpi, q, out),
            None => encode::png(self.raster, area, self.dpi, out),
        }
        .map_err(DrawError::Encode)
    }
}

/// PDF·.ai — 같은 PDF 바이트(.ai 는 확장자만 다름).
struct Vector<'p>(&'p [u8]);

impl Exporter for Vector<'_> {
    fn write(&self, _: Option<(u32, u32)>, out: &mut dyn Write) -> Result<(), DrawError> {
        out.write_all(self.0)
            .map_err(|e| DrawError::Encode(EncodeError::Io(e)))
    }
}

/// 형식마다 출력기. 그릴 준비는 그 종류를 처음 부를 때 한 번만(PNG·JPG 는 Raster 하나, PDF·.ai 는 PDF 하나).
pub(super) struct Drawers<'a> {
    inputs: &'a Inputs,
    grid: (u32, u32),
    dpi: u16,
    jpg_quality: Option<u8>,
    raster: OnceCell<Result<Raster<'a>, DrawError>>,
    pdf: OnceCell<Result<Pdf, DrawError>>,
}

impl<'a> Drawers<'a> {
    /// `grid` = (열, 행). `jpg_quality` 는 JPG 를 골랐을 때만 Some.
    pub(super) fn new(
        inputs: &'a Inputs,
        grid: (u32, u32),
        dpi: u16,
        jpg_quality: Option<u8>,
    ) -> Self {
        Self {
            inputs,
            grid,
            dpi,
            jpg_quality,
            raster: OnceCell::new(),
            pdf: OnceCell::new(),
        }
    }

    pub(super) fn get(&self, format: OutputFormat) -> Result<Box<dyn Exporter + '_>, &DrawError> {
        let scene = &self.inputs.scene;
        let size = (scene.width, scene.height);
        match format {
            OutputFormat::Png | OutputFormat::Jpg => {
                let raster = self.raster.get_or_init(|| {
                    let max = popeditor_core::limits::get().preset_size_max_px;
                    let fonts = self.inputs.raster_fonts();
                    Raster::new(scene, &fonts, &self.inputs.images, size.0, size.1, max)
                        .map_err(DrawError::Raster)
                });
                Ok(Box::new(Image {
                    raster: raster.as_ref()?,
                    size,
                    grid: self.grid,
                    dpi: self.dpi,
                    jpg_quality: self.jpg_quality.filter(|_| format == OutputFormat::Jpg),
                }))
            }
            OutputFormat::Pdf | OutputFormat::Ai => {
                let pdf = self.pdf.get_or_init(|| pdf(self.inputs, self.dpi.into()));
                Ok(Box::new(Vector(&pdf.as_ref()?.bytes)))
            }
        }
    }

    /// 그려 둔 PDF(윤곽선 경고용). 그리지 않았거나 실패했으면 None.
    pub(super) fn pdf_done(&self) -> Option<&Pdf> {
        self.pdf.get().and_then(|p| p.as_ref().ok())
    }
}

/// 한 형식이 만들 파일: 전체 1장, PNG·JPG 이고 분할이 1×1 이 아니면 그 뒤 타일(행 우선).
pub(super) fn files(format: OutputFormat, (cols, rows): (u32, u32)) -> Vec<ExportFile> {
    let tiled = matches!(format, OutputFormat::Png | OutputFormat::Jpg) && (cols, rows) != (1, 1);
    let tiles = (1..=rows)
        .flat_map(|r| (1..=cols).map(move |c| Some((r, c))))
        .filter(|_| tiled);
    iter::once(None)
        .chain(tiles)
        .map(|tile| ExportFile { format, tile })
        .collect()
}

/// 타일 영역: 칸 크기는 내림, 나머지 px 는 마지막 열·행(F9).
fn region((w, h): (u32, u32), (cols, rows): (u32, u32), tile: Option<(u32, u32)>) -> Region {
    let Some((row, col)) = tile else {
        return Region { x: 0, y: 0, w, h };
    };
    let span = |len: u32, n: u32, i: u32| {
        let start = len / n * (i - 1);
        (start, if i == n { len - start } else { len / n })
    };
    let ((x, w), (y, h)) = (span(w, cols, col), span(h, rows, row));
    Region { x, y, w, h }
}

/// PDF 를 별도 스레드에서 그린다 — krilla 패닉이 명령 스레드를 끊지 않게 Panic 으로 바꾼다.
pub(super) fn pdf(inputs: &Inputs, dpi: u32) -> Result<Pdf, DrawError> {
    let fonts: Vec<PdfFont<'_>> = inputs
        .fonts
        .iter()
        .map(|f| PdfFont {
            key: f.key.clone(),
            bytes: &f.bytes,
            embeddable: f.embeddable,
        })
        .collect();
    let size = (inputs.scene.width, inputs.scene.height);
    let max_mm = popeditor_core::limits::get().pdf_page_max_mm;
    let draw = || pdf::write(&inputs.scene, &fonts, &inputs.images, size, dpi, max_mm);
    thread::scope(|s| s.spawn(draw).join())
        .map_err(|_| DrawError::Panic)?
        .map_err(DrawError::Pdf)
}

/// 그리기 오류 → E_ 코드. 자산·폰트(자기 저장 파일) 손상 = E_FILE_BROKEN(fault), 그 밖 = E_SAVE(`name` = 파일 이름만).
pub(super) fn app_error(e: &DrawError, id: &str, name: &str) -> AppError {
    let save = || AppError::new(ErrorCode::Save, &[("path", name)]);
    let asset = |src: &str| {
        let file = format!("projects/{id}/assets/{src}");
        AppError::new(ErrorCode::FileBroken, &[("file", &file)]).fault()
    };
    let font = |k: &FontKey| AppError::new(ErrorCode::FileBroken, &[("file", &k.family)]).fault();
    let err = match e {
        DrawError::Raster(r) | DrawError::Encode(EncodeError::Raster(r)) => match r {
            RasterError::NoImage { src } | RasterError::BrokenImage { src } => asset(src),
            RasterError::NoFont(k)
            | RasterError::BrokenFont(k)
            | RasterError::BadGlyph { font: k, .. } => font(k),
            RasterError::BadSize { .. } | RasterError::BadRegion(_) => save(),
        },
        DrawError::Pdf(p) => match p {
            PdfError::NoImage { src } | PdfError::BrokenImage { src } | PdfError::Svg { src } => {
                asset(src)
            }
            PdfError::NoFont(k)
            | PdfError::BrokenFont(k)
            | PdfError::BadGlyph { font: k, .. }
            | PdfError::BadCluster { font: k } => font(k),
            // 페이지 상한은 run 이 그리기 전에 같은 식으로 E_RANGE 로 거부한다(check_page).
            PdfError::PageTooLarge { .. } | PdfError::BadSize { .. } | PdfError::Write(_) => save(),
        },
        DrawError::Encode(_) | DrawError::Panic => save(),
    };
    err.with_cause(format_args!("export draw err={e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t9_4_tiles_put_remainder_on_last_column_and_row() {
        let size = (1081, 1922);
        let got: Vec<Region> = files(OutputFormat::Png, (2, 2))
            .iter()
            .map(|f| region(size, (2, 2), f.tile))
            .collect();
        let r = |x, y, w, h| Region { x, y, w, h };
        let want = [
            r(0, 0, 1081, 1922),
            r(0, 0, 540, 961),
            r(540, 0, 541, 961),
            r(0, 961, 540, 961),
            r(540, 961, 541, 961),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn vector_formats_and_single_grid_have_no_tiles() {
        for format in [OutputFormat::Pdf, OutputFormat::Ai] {
            assert_eq!(files(format, (2, 2)), [ExportFile { format, tile: None }]);
        }
        assert_eq!(files(OutputFormat::Jpg, (1, 1)).len(), 1);
        assert_eq!(files(OutputFormat::Jpg, (3, 1)).len(), 4);
    }
}
