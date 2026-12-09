// assets::pdfium: hayro 가 못 그린 PDF 첫 페이지를 pdfium 으로 다시 그리는 대비책(render.md R6). 그리기 자식(pdf_child)
// 안에서만 부른다. 라이브러리는 실행 중 동적 로드만, 찾는 곳은 실행 파일 폴더 기준 고정 두 곳뿐(환경 변수로 바꾸지 않음).
// 없거나 못 그리면 None(호출자가 hayro 결과대로 참고만). 출력 규칙은 hayro 쪽과 같다(1pt = 1px·흰 바탕·`scale` 상한).
// shortcut: 바이너리 출처·고정·검증은 단계 7 번들 전에 정한다(사용자 확인), 그때까지 동봉하지 않아 늘 None.

use std::path::{Path, PathBuf};

use hayro::vello_cpu::Pixmap;
use pdfium_render::prelude::{PdfColor, PdfRenderConfig, Pdfium};

use super::pdf_child::scale;
use crate::platform;

/// 라이브러리 후보: 실행 파일 옆, AppImage 안 `../lib/popeditor/`.
pub(super) fn library_candidates(exe_dir: &Path) -> [PathBuf; 2] {
    let name = platform::pdfium_library_name();
    let appimage = exe_dir.join("../lib/popeditor");
    [exe_dir.join(name), appimage.join(name)]
}

/// 실행 파일 폴더에서 라이브러리를 찾아 첫 페이지를 PNG 로. 라이브러리가 없으면 불러오지 않고 None.
pub(super) fn draw(pdf: &[u8]) -> Option<Vec<u8>> {
    let exe = std::env::current_exe().ok()?;
    let lib = library_candidates(exe.parent()?)
        .into_iter()
        .find(|p| p.is_file())?;
    draw_with(&lib, pdf)
}

/// `lib` 을 불러 첫 페이지를 원래 크기(1pt = 1px, 상한을 넘으면 줄임)의 흰 바탕 PNG 로. 실패는 모두 None.
pub(super) fn draw_with(lib: &Path, pdf: &[u8]) -> Option<Vec<u8>> {
    let pdfium = Pdfium::new(Pdfium::bind_to_library(lib).ok()?);
    let doc = pdfium.load_pdf_from_byte_slice(pdf, None).ok()?;
    let page = doc.pages().first().ok()?;
    let (w, h) = (page.width().value, page.height().value);
    let s = scale(w, h);
    // hayro 처럼 내림(`as` 는 음수·NaN 을 0 으로) — 상한을 넘지 않는다. 한 변 상한 16384 는 u16 안이다.
    let (pw, ph) = ((w * s) as u16, (h * s) as u16);
    if pw == 0 || ph == 0 {
        return None;
    }
    let config = PdfRenderConfig::new()
        .set_fixed_size(pw.into(), ph.into())
        .set_clear_color(PdfColor::WHITE);
    let rgba = page.render_with_config(&config).ok()?.as_rgba_bytes();
    let mut pixmap = Pixmap::new(pw, ph);
    let buf = pixmap.data_as_u8_slice_mut();
    if rgba.len() != buf.len() {
        return None;
    }
    // 흰 바탕을 먼저 칠해 알파가 모두 255 라 곱셈 전후 값이 같다.
    buf.copy_from_slice(&rgba);
    pixmap.into_png().ok()
}
