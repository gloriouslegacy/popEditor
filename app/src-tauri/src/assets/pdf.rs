// assets::pdf: 참고 PDF·PDF 호환 .ai(헤더 `%PDF-`) 판별과 첫 페이지 → PNG(hayro, render.md R6·명세 F5).
// 믿을 수 없는 입력: 50MB 상한(mod 가 먼저), 출력 한 변 ≤ limits.json 캔버스 상한, 그리기 실패·패닉 = 참고만(None).

use std::borrow::Cow;
use std::panic::{catch_unwind, AssertUnwindSafe};

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

use super::{broken, Asset, Importer, MIB};
use crate::error::AppError;

const MAGIC: &[u8] = b"%PDF-";
const LIMITS_JSON: &str = include_str!("../../../shared/limits.json");

/// PDF·.ai 각 50MB(명세 F5).
pub(super) struct Pdfs;

impl Importer for Pdfs {
    fn exts(&self) -> &'static [&'static str] {
        &["pdf", "ai"]
    }

    // shortcut: limits.json 에 첨부 크기 키가 없어 여기 상수, 키가 생기면 거기서 읽는다.
    fn max_bytes(&self) -> usize {
        50 * MIB
    }

    fn convert<'a>(
        &self,
        name: &str,
        _ext: &str,
        bytes: &'a [u8],
    ) -> Result<Option<Asset<'a>>, AppError> {
        first_page(name, bytes)
    }
}

/// 그리기 실패의 두 갈래: 파일 자체를 못 읽음(E_FILE_BROKEN) / 읽었지만 못 그림(참고만).
enum Fail {
    Broken(String),
    NotDrawn(String),
}

/// 헤더 `%PDF-` 가 없거나(PDF 호환 아닌 .ai 포함) 열 수 없음·페이지 없음 = E_FILE_BROKEN.
/// 첫 페이지를 못 그리면(패닉 포함) WARN 한 줄 후 None(배경 없이 참고만, 명세 F5).
pub(super) fn first_page(name: &str, bytes: &[u8]) -> Result<Option<Asset<'static>>, AppError> {
    if !bytes.starts_with(MAGIC) {
        return Err(broken(name).with_cause("pdf header missing"));
    }
    // shortcut: hayro 에 시간 제한·취소가 없어 끝나지 않는 그리기는 막지 못함, hayro 가 취소를 지원하거나 멈춤이 보고되면 다시 본다.
    let drawn = catch_unwind(AssertUnwindSafe(|| draw(bytes)))
        .unwrap_or_else(|_| Err(Fail::NotDrawn("render panic".to_owned())));
    match drawn {
        Ok((png, w, h)) => Ok(Some(Asset {
            ext: "png",
            mime: "image/png",
            bytes: Cow::Owned(png),
            w,
            h,
        })),
        Err(Fail::Broken(why)) => Err(broken(name).with_cause(why)),
        Err(Fail::NotDrawn(why)) => {
            log::warn!(target: "assets", "pdf first page not drawn, reference only name={name:?} reason={why}");
            Ok(None)
        }
    }
}

/// 첫 페이지를 원래 크기(1pt = 1px)로, 긴 변이 캔버스 상한을 넘으면 줄여 흰 바탕 PNG 로. (PNG, 폭, 높이).
fn draw(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), Fail> {
    let pdf = Pdf::new(bytes.to_vec()).map_err(|e| Fail::Broken(format!("pdf load {e:?}")))?;
    let page = pdf.pages().first();
    let page = page.ok_or_else(|| Fail::Broken("pdf has no pages".to_owned()))?;
    let (w, h) = page.render_dimensions();
    let scale = (max_side() / w.max(h)).min(1.0);
    let settings = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };
    let cache = RenderCache::new();
    let interp = InterpreterSettings::default();
    let pixmap = render(page, &cache, &interp, &RenderSettings::default(), &settings);
    let (pw, ph) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
    if pw == 0 || ph == 0 {
        return Err(Fail::NotDrawn(format!("empty page w={w} h={h}")));
    }
    let png = pixmap.into_png();
    let png = png.map_err(|e| Fail::NotDrawn(format!("png encode {e}")))?;
    Ok((png, pw, ph))
}

/// 출력 한 변 상한 = limits.json `presetSizeMaxPx`(캔버스 상한).
fn max_side() -> f32 {
    let limits: serde_json::Value =
        serde_json::from_str(LIMITS_JSON).expect("embedded limits.json parses");
    limits["presetSizeMaxPx"]
        .as_f64()
        .expect("limits.json presetSizeMaxPx is a number") as f32
}

#[cfg(test)]
#[path = "pdf_tests.rs"]
mod tests;
