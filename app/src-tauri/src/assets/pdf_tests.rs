// assets::pdf 테스트 — 첫 페이지 PNG·캔버스 상한 축소·헤더/손상 E_FILE_BROKEN. PDF 는 코드로 만든 작은 바이트만.
use super::*;
use crate::assets::tests::{code, sample_pdf};

fn drawn(name: &str, bytes: &[u8]) -> Asset<'static> {
    first_page(name, bytes).unwrap().expect("drawn")
}

fn png_size(png: &[u8]) -> (usize, usize) {
    let s = imagesize::blob_size(png).expect("png header");
    (s.width, s.height)
}

#[test]
fn first_page_is_drawn_at_page_size_as_png() {
    let a = drawn("a.pdf", &sample_pdf(200, 100));
    assert_eq!((a.ext, a.mime, a.w, a.h), ("png", "image/png", 200, 100));
    assert_eq!(png_size(&a.bytes), (200, 100));
}

#[test]
fn long_side_is_scaled_down_to_canvas_limit() {
    assert_eq!(max_side(), 16384.0);
    let a = drawn("wide.pdf", &sample_pdf(20000, 100));
    assert!(a.w <= 16384 && a.w >= 16380, "w={}", a.w);
    assert_eq!(png_size(&a.bytes), (a.w as usize, a.h as usize));
}

#[test]
fn missing_header_or_unreadable_pdf_is_e_file_broken() {
    let run = |b: &[u8]| code(first_page("b.ai", b).map(|a| a.map(|_| ())));
    assert_eq!(run(b"%!PS-Adobe-3.0 EPSF-3.0\n"), "E_FILE_BROKEN");
    assert_eq!(run(b""), "E_FILE_BROKEN");
    assert_eq!(run(b"%PDF-1.7\n\x00\x01\x02"), "E_FILE_BROKEN");
    let mut cut = sample_pdf(10, 10);
    cut.truncate(20);
    assert_eq!(run(&cut), "E_FILE_BROKEN");
}

#[test]
fn page_that_shrinks_to_zero_pixels_is_reference_only() {
    // 0×0 MediaBox 는 hayro 가 A4 로 그린다. 폭 1pt·높이 10억pt 는 축소하면 폭 0px 이 된다.
    let a4 = drawn("z.pdf", &sample_pdf(0, 0));
    assert_eq!((a4.w, a4.h), (595, 841));
    let thin = first_page("thin.pdf", &sample_pdf(1, 1_000_000_000));
    assert!(thin.unwrap().is_none());
}
