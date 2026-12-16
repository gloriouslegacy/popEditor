// export::print: 인쇄 그림(F9 결정 — PDF 와 같은 시안을 그림으로 그려 화면이 `window.print()` 로 OS 인쇄 창을 연다,
// s6-precheck P0a). 같은 scene 을 Raster 로 그려 PNG 로 tmp(popasset `tmp` 영역)에 put_asset 한다. 한 변은 limits
// `printImageMaxPx` 이하로 비율을 지켜 줄인다(웹뷰 메모리, s6-structure §4-3). tmp 소유·비우기는 assets 그대로이고,
// 여기서는 바로 앞 인쇄 그림 하나만 지워 쌓이지 않게 한다. 로그는 명령 종단 한 줄(D6-1).
use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use popeditor_render::encode;
use popeditor_render::raster::{Raster, Region};
use serde::Serialize;

use super::exporter::{self, DrawError};
use super::inputs::{self, Inputs};
use crate::error::AppError;
use crate::fonts::FontStore;
use crate::projects::ProjectStore;
use crate::storage::{self, tmp, AssetKey};

/// 그리기 오류 params 의 대상(데이터 폴더 기준 상대 경로).
const TMP_REL: &str = "tmp/assets";

/// 바로 앞에 만든 인쇄 그림(다음 그림을 만들면 지운다).
static LAST: Mutex<Option<AssetKey>> = Mutex::new(None);

/// 화면이 `popasset://tmp/<key>` 로 띄울 그림 + 프리셋 DPI 기준 실제 크기(원본 캔버스 px ÷ DPI × 25.4).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrintImage {
    pub(super) key: String,
    width_mm: f64,
    height_mm: f64,
}

/// export_run 과 같은 차례 안에서 만든다(큰 그리기가 메모리를 동시에 잡지 않게). 없거나 형식 밖 id = None.
/// `attached` = 그 키가 첨부(tmp 를 함께 쓰는 키)인지 — 첨부와 같은 키면 앞 그림이어도 지우지 않는다.
pub(super) fn image(
    projects: &ProjectStore,
    fonts: &FontStore,
    data_dir: &Path,
    id: &str,
    attached: &dyn Fn(&str) -> bool,
) -> Result<Option<PrintImage>, AppError> {
    let _turn = super::turn();
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    make(projects, fonts, (data_dir, attached), id, &mut last)
}

/// 그리기 → tmp 에 쓰기 → 앞 그림 지우기. 쓰기가 실패하면 앞 그림은 그대로 남는다.
fn make(
    projects: &ProjectStore,
    fonts: &FontStore,
    (data_dir, attached): (&Path, &dyn Fn(&str) -> bool),
    id: &str,
    last: &mut Option<AssetKey>,
) -> Result<Option<PrintImage>, AppError> {
    let Some(inputs) = inputs::gather(projects, fonts, id)? else {
        return Ok(None);
    };
    let dpi = inputs.meta.preset.dpi;
    let max = popeditor_core::limits::get().print_image_max_px;
    let png = draw(&inputs, dpi, max).map_err(|e| exporter::app_error(&e, id, TMP_REL))?;
    let dir = tmp::tmp_assets_dir(data_dir);
    let key = storage::put_asset(&dir, &png, "png")?;
    let old = last.replace(key.clone());
    if let Some(old) = old.filter(|old| *old != key && !attached(old.as_str())) {
        remove_old(&dir, &old);
    }
    let mm = |px: u32| f64::from(px) / f64::from(dpi) * 25.4;
    Ok(Some(PrintImage {
        key: key.as_str().to_owned(),
        width_mm: mm(inputs.scene.width),
        height_mm: mm(inputs.scene.height),
    }))
}

/// 줄인 크기로 그려 PNG 바이트로. pHYs DPI 도 같은 비율로 줄여 그림 속 실제 크기를 지킨다.
fn draw(inputs: &Inputs, dpi: u32, max: u32) -> Result<Vec<u8>, DrawError> {
    let scene = &inputs.scene;
    let (w, h) = fit((scene.width, scene.height), max);
    let fonts = inputs.raster_fonts();
    let raster =
        Raster::new(scene, &fonts, &inputs.images, w, h, max).map_err(DrawError::Raster)?;
    let scaled = u64::from(dpi) * u64::from(w.max(h)) / u64::from(scene.width.max(scene.height));
    let dpi = u16::try_from(scaled).unwrap_or(u16::MAX);
    let mut png = Vec::new();
    encode::png(&raster, Region { x: 0, y: 0, w, h }, dpi, &mut png).map_err(DrawError::Encode)?;
    Ok(png)
}

/// 긴 변이 `max` 이하가 되게 비율을 지켜 줄인다(반올림, 최소 1). 이미 작으면 그대로.
fn fit((w, h): (u32, u32), max: u32) -> (u32, u32) {
    let long = u64::from(w.max(h));
    if long <= u64::from(max) {
        return (w, h);
    }
    let side = |s: u32| ((u64::from(s) * u64::from(max) + long / 2) / long).max(1) as u32;
    (side(w), side(h))
}

/// 앞 그림 지우기. 이미 없으면(tmp 비우기 뒤) 그대로, 못 지우면 WARN 한 줄(다음 tmp 비우기 때 지워진다).
fn remove_old(dir: &Path, old: &AssetKey) {
    if let Err(e) = fs::remove_file(dir.join(old.as_str())) {
        if e.kind() != io::ErrorKind::NotFound {
            let key = &old.as_str()[..12];
            log::warn!(target: "export", "print old image kept key={key} kind={:?} err={e}", e.kind());
        }
    }
}

#[cfg(test)]
#[path = "print_tests.rs"]
mod tests;
