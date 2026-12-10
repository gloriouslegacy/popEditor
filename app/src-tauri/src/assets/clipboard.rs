// assets::clipboard: 클립보드 첨부(명세 F5) — 백엔드가 OS 클립보드를 읽어 ① 복사한 파일 목록(일반 파일만, import 와 같은
// 검사·저장) ② 없으면 래스터 그림(픽셀 상한 → PNG, 20MB 넘으면 흰 배경 JPG) ③ 둘 다 없으면 empty. 그림 데이터 SVG 는 읽지 않는다.
// 한계: arboard 는 그림 전체(RGBA)를 메모리에 올린 뒤에야 크기를 알려 줘 픽셀 상한은 읽은 다음에만 검사된다.

use std::borrow::Cow;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::Duration;

use serde::Serialize;

use super::{
    broken, clean_name, import, size_error, type_error, Asset, Imported, TmpAssets, IMPORTERS,
};
use crate::error::{self, pixels_text, AppError, ErrorCode};

/// JPG 로 바꿀 때 품질(명세 F5, 사용자 확정).
const JPEG_QUALITY: u8 = 90;
const PASTED_NAME: &str = "붙여넣은 이미지";
/// 파일 목록에서 결과로 남길 줄(추가 + 오류, 마지막 한 줄은 E_TOO_MANY 몫) = 첨부 상한 × 이 값. 형식 밖·깨진 파일이
/// 섞여도 남은 자리를 채울 여유는 두고, 수천 줄 목록을 끝까지 돌지는 않는다.
const ROWS_PER_SLOT: usize = 3;

/// 붙여넣기 동시 1건(앱 전체 — 클립보드는 프로세스 하나에 하나).
static BUSY: AtomicBool = AtomicBool::new(false);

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

    fn push(&mut self, r: Result<Imported, AppError>) {
        match r {
            Ok(v) => self.added.push(v),
            Err(e) => self.errors.push(e),
        }
    }
}

/// 앱 진입: 자리는 `BUSY`, 읽기 시간 제한은 limits `clipboardReadTimeoutSecs`.
pub(super) fn paste<F>(
    tmp: &TmpAssets,
    read: F,
    remaining: i64,
    next_index: i64,
) -> Result<Pasted, AppError>
where
    F: FnOnce() -> Result<Clip, String> + Send + 'static,
{
    let timeout = Duration::from_secs(popeditor_core::limits::get().clipboard_read_timeout_secs);
    paste_with(tmp, read, remaining, next_index, &BUSY, timeout)
}

/// 인자 검사(남은 자리 0~첨부 상한, 번호 1 이상) → 자리 잡기(다른 붙여넣기 진행 중이면 E_CLIPBOARD_READ)
/// → 클립보드 읽기(실제 `read_os`, 테스트는 가짜. Err = 로그용 원인, `timeout` 넘김 = E_CLIPBOARD_READ)
/// → 파일 목록 또는 그림 가져오기. 읽기 실패 = E_CLIPBOARD_READ.
fn paste_with<F>(
    tmp: &TmpAssets,
    read: F,
    remaining: i64,
    next_index: i64,
    busy: &'static AtomicBool,
    timeout: Duration,
) -> Result<Pasted, AppError>
where
    F: FnOnce() -> Result<Clip, String> + Send + 'static,
{
    let max = popeditor_core::limits::get().attachments_max;
    let Some(slots) = usize::try_from(remaining).ok().filter(|r| *r <= max) else {
        return Err(format_error("remaining", &format!("0~{max}")));
    };
    if !(1..i64::MAX).contains(&next_index) {
        return Err(format_error("nextIndex", "1"));
    }
    let read_error = |cause: String| AppError::new(ErrorCode::ClipboardRead, &[]).with_cause(cause);
    let slot = Slot::take(busy).ok_or_else(|| read_error("busy: paste in progress".to_owned()))?;
    let clip = read_within(read, &slot, timeout).map_err(read_error)?;
    let mut out = Pasted {
        added: Vec::new(),
        errors: Vec::new(),
        empty: false,
        next_index,
    };
    match clip {
        Clip::Files(paths) => add_files(tmp, &mut out, &paths, slots, max),
        Clip::Image { .. } if slots == 0 => out.errors.push(too_many(max, "remaining=0")),
        Clip::Image { w, h, rgba } => {
            let r = from_image(tmp, w, h, &rgba, next_index);
            out.next_index += i64::from(r.is_ok());
            out.push(r);
        }
        Clip::Nothing => out.empty = true,
    }
    Ok(out)
}

/// 붙여넣기 자리. 마지막 사본이 사라질 때(붙여넣기와 읽기 스레드가 모두 끝남) 비운다 — 시간 초과로 남은
/// 읽기 스레드가 있는 동안 새 읽기 스레드를 띄우지 않는다.
struct Slot(&'static AtomicBool);

impl Slot {
    fn take(busy: &'static AtomicBool) -> Option<Arc<Slot>> {
        let taken = busy.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed);
        taken.ok().map(|_| Arc::new(Slot(busy)))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// 읽기는 따로 스레드에서 하고 `timeout` 까지만 기다린다. 늦게 끝난 읽기의 결과는 버린다.
fn read_within<F>(read: F, slot: &Arc<Slot>, timeout: Duration) -> Result<Clip, String>
where
    F: FnOnce() -> Result<Clip, String> + Send + 'static,
{
    let (tx, rx) = mpsc::sync_channel(1);
    let held = Arc::clone(slot);
    thread::Builder::new()
        .name("clipboard-read".to_owned())
        .spawn(move || {
            let _held = held;
            if tx.send(read()).is_err() {
                log::debug!(target: "assets", "clipboard read finished after timeout, result dropped");
            }
        })
        .map_err(|e| format!("spawn: {e}"))?;
    match rx.recv_timeout(timeout) {
        Ok(r) => r,
        Err(RecvTimeoutError::Timeout) => Err(format!("timeout {}ms", timeout.as_millis())),
        Err(RecvTimeoutError::Disconnected) => Err("reader thread panicked".to_owned()),
    }
}

/// 파일마다 import 검사. 자리가 차거나 결과 줄이 첨부 상한 × ROWS_PER_SLOT 에 닿으면 E_TOO_MANY 한 번 뒤 멈춘다.
fn add_files(tmp: &TmpAssets, out: &mut Pasted, paths: &[PathBuf], slots: usize, max: usize) {
    let rows = max * ROWS_PER_SLOT;
    for path in paths {
        let seen = out.added.len() + out.errors.len();
        if out.added.len() == slots || seen + 1 >= rows {
            let cause = format!("remaining={slots} seen={seen} rows={rows}");
            out.errors.push(too_many(max, &cause));
            return;
        }
        out.push(from_file(tmp, path, &read_regular));
    }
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

type Open<'a> = &'a dyn Fn(&Path, &str) -> Result<Vec<u8>, AppError>;

/// 파일 하나: 확장자가 형식 밖이면 열지 않고 E_FILE_TYPE, 아니면 `open`(실제 `read_regular`) 뒤 `import` 와 같은
/// 검사·저장. 이름은 경로의 마지막 조각(정리본).
fn from_file(tmp: &TmpAssets, path: &Path, open: Open) -> Result<Imported, AppError> {
    let name = path.file_name().map(|n| clean_name(&n.to_string_lossy()));
    let name = name.unwrap_or_else(|| "?".to_owned());
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    let ext = ext.unwrap_or_default();
    if !IMPORTERS.iter().any(|i| i.exts().contains(&ext.as_str())) {
        return Err(type_error(&name).with_cause("type checked before open"));
    }
    let bytes = open(path, &name)?;
    import(tmp, &name, &bytes)
}

/// UNC·장치 경로(`\\host\share`·`\\?\`·`\\.\`, `/` 로 쓴 것 포함 — 순수 문자열 검사라 OS 무관)·상대 경로(호스트가
/// 붙은 file URI)·링크·폴더·장치는 E_FILE_TYPE. 가장 큰 형식 상한 +1 바이트까지만 읽어 넘치는 파일은 `import` 가
/// 그 형식의 E_FILE_SIZE 로 거부한다.
fn read_regular(path: &Path, name: &str) -> Result<Vec<u8>, AppError> {
    let lead = path.as_os_str().to_string_lossy();
    let lead = lead.get(..2).unwrap_or_default();
    if lead.len() == 2 && lead.bytes().all(|b| b == b'\\' || b == b'/') {
        return Err(type_error(name).with_cause("unc or device path"));
    }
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

fn too_many(max: usize, cause: &str) -> AppError {
    let (field, n) = (error::text("L_FIELD_ATTACH"), max.to_string());
    let err = AppError::new(ErrorCode::TooMany, &[("field", field), ("n", &n)]);
    err.with_cause(cause)
}

fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
