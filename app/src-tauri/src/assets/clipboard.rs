// assets::clipboard: 클립보드 첨부(명세 F5) — 백엔드가 OS 클립보드를 읽어 ① 복사한 파일 목록(일반 파일만, import 와 같은
// 검사·저장) ② 없으면 래스터 그림(픽셀 상한 → PNG, 20MB 넘으면 흰 배경 JPG) ③ 둘 다 없으면 empty. 그림 데이터 SVG 는 읽지 않는다.

use std::borrow::Cow;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

use serde::Serialize;

use super::{broken, clean_name, import, size_error, type_error, Asset, Imported, TmpAssets};
use crate::error::{self, AppError, ErrorCode};

/// JPG 로 바꿀 때 품질(명세 F5, 사용자 확정).
const JPEG_QUALITY: u8 = 90;
const PASTED_NAME: &str = "붙여넣은 이미지";

/// 클립보드에서 읽은 것. 파일 목록(비어 있지 않음)이 있으면 그림은 보지 않는다. 그림은 RGBA 8bit, w·h ≥ 1.
pub(super) enum Clip {
    Files(Vec<PathBuf>),
    Image { w: u32, h: u32, rgba: Vec<u8> },
    Nothing,
}

/// 붙여넣기 결과: 추가된 첨부 · 파일별 오류 · 쓸 것 없음(화면이 I_CLIPBOARD_EMPTY) · 다음 그림 번호.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pasted {
    added: Vec<Imported>,
    errors: Vec<AppError>,
    empty: bool,
    next_index: i64,
}

impl Pasted {
    /// 종단 로그 조각. 파일 이름·경로 없이 개수와 오류 원인만.
    pub(super) fn summary(&self) -> String {
        let causes: Vec<&str> = self
            .errors
            .iter()
            .map(|e| e.cause().unwrap_or("-"))
            .collect();
        let (added, errors) = (self.added.len(), self.errors.len());
        let (empty, next) = (self.empty, self.next_index);
        format!("added={added} errors={errors} causes={causes:?} empty={empty} next={next}")
    }
}

/// 인자 검사(남은 자리 0~첨부 상한, 번호 1 이상) → 클립보드 읽기(실제 `read_os`, 테스트는 가짜. Err = 로그용 원인)
/// → 파일 목록 또는 그림 가져오기. 읽기 실패 = E_CLIPBOARD_READ.
pub(super) fn paste(
    tmp: &TmpAssets,
    read: &dyn Fn() -> Result<Clip, String>,
    remaining: i64,
    next_index: i64,
) -> Result<Pasted, AppError> {
    let max = popeditor_core::limits::get().attachments_max;
    let Some(slots) = usize::try_from(remaining).ok().filter(|r| *r <= max) else {
        return Err(format_error("remaining", &format!("0~{max}")));
    };
    if !(1..i64::MAX).contains(&next_index) {
        return Err(format_error("nextIndex", "1"));
    }
    let clip =
        read().map_err(|cause| AppError::new(ErrorCode::ClipboardRead, &[]).with_cause(cause))?;
    let mut out = Pasted {
        added: Vec::new(),
        errors: Vec::new(),
        empty: false,
        next_index,
    };
    let push = |out: &mut Pasted, r: Result<Imported, AppError>| match r {
        Ok(v) => out.added.push(v),
        Err(e) => out.errors.push(e),
    };
    match clip {
        Clip::Files(paths) => {
            for path in &paths {
                if out.added.len() == slots {
                    out.errors.push(too_many(max, slots));
                    break;
                }
                push(&mut out, from_file(tmp, path));
            }
        }
        Clip::Image { .. } if slots == 0 => out.errors.push(too_many(max, slots)),
        Clip::Image { w, h, rgba } => {
            let r = from_image(tmp, w, h, &rgba, next_index);
            out.next_index += i64::from(r.is_ok());
            push(&mut out, r);
        }
        Clip::Nothing => out.empty = true,
    }
    Ok(out)
}

/// OS 클립보드: 파일 목록(Windows CF_HDROP·Linux text/uri-list 의 file URI) → 없으면 그림(RGBA). 형식 없음은 오류가 아니다.
pub(super) fn read_os() -> Result<Clip, String> {
    let mut board = arboard::Clipboard::new().map_err(|e| format!("open: {e}"))?;
    match board.get().file_list() {
        Ok(files) if !files.is_empty() => return Ok(Clip::Files(files)),
        Ok(_) | Err(arboard::Error::ContentNotAvailable) => {}
        Err(e) => return Err(format!("file list: {e}")),
    }
    let img = match board.get_image() {
        Ok(img) => img,
        Err(arboard::Error::ContentNotAvailable) => return Ok(Clip::Nothing),
        Err(e) => return Err(format!("image: {e}")),
    };
    let len = img
        .width
        .checked_mul(img.height)
        .and_then(|p| p.checked_mul(4));
    match (u32::try_from(img.width), u32::try_from(img.height)) {
        (Ok(w), Ok(h)) if w > 0 && h > 0 && len == Some(img.bytes.len()) => Ok(Clip::Image {
            w,
            h,
            rgba: img.bytes.into_owned(),
        }),
        _ => Err(format!(
            "image shape {}x{} bytes={}",
            img.width,
            img.height,
            img.bytes.len()
        )),
    }
}

/// 파일 하나: 일반 파일만 읽고 `import` 와 같은 검사·저장. 이름은 경로의 마지막 조각(정리본).
fn from_file(tmp: &TmpAssets, path: &Path) -> Result<Imported, AppError> {
    let name = path.file_name().map(|n| clean_name(&n.to_string_lossy()));
    let name = name.unwrap_or_else(|| "?".to_owned());
    let bytes = read_regular(path, &name)?;
    import(tmp, &name, &bytes)
}

/// 상대 경로(호스트가 붙은 file URI)·링크·폴더·장치는 E_FILE_TYPE. 가장 큰 형식 상한 +1 바이트까지만 읽어
/// 넘치는 파일은 `import` 가 그 형식의 E_FILE_SIZE 로 거부한다.
fn read_regular(path: &Path, name: &str) -> Result<Vec<u8>, AppError> {
    let not_regular = || type_error(name).with_cause("not a regular file");
    if !path.is_absolute() {
        return Err(not_regular());
    }
    let io = |op: &str, e: std::io::Error| broken(name).with_cause(format!("{op} {e}"));
    let meta = fs::symlink_metadata(path).map_err(|e| io("stat", e))?;
    if !meta.file_type().is_file() {
        return Err(not_regular());
    }
    let file = File::open(path).map_err(|e| io("open", e))?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err(not_regular());
    }
    let limits = popeditor_core::limits::get();
    let cap = limits
        .attachment_image_max_bytes
        .max(limits.attachment_pdf_max_bytes) as u64
        + 1;
    let mut bytes = Vec::new();
    file.take(cap)
        .read_to_end(&mut bytes)
        .map_err(|e| io("read", e))?;
    Ok(bytes)
}

/// 그림 하나: 픽셀 상한 → PNG(20MB 이하) → 아니면 흰 배경 JPG → 그래도 넘으면 E_FILE_SIZE. 오류 이름은 늘 `.png`.
fn from_image(tmp: &TmpAssets, w: u32, h: u32, rgba: &[u8], n: i64) -> Result<Imported, AppError> {
    let limits = popeditor_core::limits::get();
    let name = format!("{PASTED_NAME} {n}.png");
    let max_px = limits.attachment_image_max_pixels;
    if u64::from(w) * u64::from(h) > max_px {
        let limit = pixels_text(max_px);
        let err = AppError::new(
            ErrorCode::ImagePixels,
            &[("file", &name), ("limit", &limit)],
        );
        return Err(err.with_cause(format!("pixels {w}x{h}")));
    }
    let max = limits.attachment_image_max_bytes;
    // 인코딩은 import 와 같은 변환 자리(동시 1건)에서.
    let _one = tmp.convert.lock().unwrap_or_else(PoisonError::into_inner);
    let png = encode_png(w, h, rgba).map_err(|e| broken(&name).with_cause(format!("png {e}")))?;
    let (bytes, ext, mime) = if png.len() <= max {
        (png, "png", "image/png")
    } else {
        let jpg = encode_jpg(w, h, rgba).map_err(|e| size_error(&name, max).with_cause(e))?;
        if jpg.len() > max {
            let sizes = format!("png={} jpg={}", png.len(), jpg.len());
            return Err(size_error(&name, max).with_cause(sizes));
        }
        (jpg, "jpg", "image/jpeg")
    };
    let asset = Asset {
        ext,
        mime,
        bytes: Cow::Owned(bytes),
        w,
        h,
    };
    tmp.store(&format!("{PASTED_NAME} {n}.{ext}"), &asset)
}

fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    Ok(out)
}

/// 투명도를 흰 배경에 합쳐 RGB 로 인코딩(명세 F5 메인 결정). JPEG 한 변 상한(65535)을 넘으면 Err.
fn encode_jpg(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let (Ok(w), Ok(h)) = (u16::try_from(w), u16::try_from(h)) else {
        return Err(format!("jpeg side {w}x{h}"));
    };
    let on_white = |c: u8, a: u8| {
        let (c, a) = (u32::from(c), u32::from(a));
        ((c * a + 255 * (255 - a) + 127) / 255) as u8
    };
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| [on_white(r, a), on_white(g, a), on_white(b, a)])
        .collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, JPEG_QUALITY)
        .encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| format!("jpeg {e}"))?;
    Ok(out)
}

fn too_many(max: usize, slots: usize) -> AppError {
    let (field, n) = (error::text("L_FIELD_ATTACH"), max.to_string());
    let err = AppError::new(ErrorCode::TooMany, &[("field", field), ("n", &n)]);
    err.with_cause(format!("remaining={slots}"))
}

fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

/// 픽셀 상한 문구 값(ai/run.rs 와 같은 규칙 — assets 는 ai 를 참조하지 않아 둘째 사본): 만 단위로 나눠떨어지고
/// 1억 미만이면 `4천만`·`2천5백만`·`50만`, 아니면 숫자 그대로.
fn pixels_text(n: u64) -> String {
    let man = n / 10_000;
    if !n.is_multiple_of(10_000) || man == 0 || man >= 10_000 {
        return n.to_string();
    }
    let part = |d: u64, unit: &str| match d {
        0 => String::new(),
        _ => format!("{d}{unit}"),
    };
    let cheon = part(man / 1000, "천");
    let baek = part(man / 100 % 10, "백");
    format!("{cheon}{baek}{}만", part(man % 100, ""))
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
