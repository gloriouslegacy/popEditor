// fonts::pc_commands: PC 폰트 명령 `fonts_list_pc`·`fonts_copy_pc`(명세 F20 T20.7, 구조안 s8 §4-4).
// 화면과는 목록 id 만 오가고 경로·face 번호는 백엔드 안에만 있다. 로그에는 결과·크기만(파일 이름·경로 금지 —
// 패밀리 이름은 업로드 검증 원인에 이스케이프되어 들어갈 수 있음).

use std::io::Read;
use std::time::Instant;

use popeditor_render::ttc_face;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::check;
use super::pc::{PcFont, PcFonts};
use super::store::FontStore;
use crate::error::{AppError, ErrorCode};
use crate::platform;

/// 화면용 PC 폰트 한 줄 — 경로·face 번호는 싣지 않는다.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PcFontDto {
    id: String,
    family: String,
    weight: u16,
    hangul: bool,
    variable: bool,
}

/// 복사 결과(화면 계약) — 내 폰트에 있는 (패밀리, 굵기).
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PcCopyDto {
    family: String,
    weight: u16,
}

/// 종단 로그용 결과: status = `saved` | `exists`(복사 없이 성공), bytes = 저장한 크기.
struct Copied {
    font: PcCopyDto,
    status: &'static str,
    bytes: usize,
}

/// PC 폰트 목록. 부를 때마다 다시 훑는다(동시 호출은 훑기 하나, pc.rs). 내장·내 폰트와 겹치는 것은 뺀다.
#[tauri::command]
pub(crate) async fn fonts_list_pc(app: AppHandle) -> Result<Vec<PcFontDto>, AppError> {
    let started = Instant::now();
    let result = blocking(app, "fonts_list_pc", |app| {
        let scanned = app.state::<PcFonts>().refresh();
        Ok(visible(&scanned, &app.state::<FontStore>()))
    })
    .await;
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(list) => log::debug!(target: "fonts", "list_pc result=ok faces={} ms={ms}", list.len()),
        Err(e) => {
            log::log!(target: "fonts", e.level(), "list_pc result=rejected {} ms={ms}", e.for_log_code())
        }
    }
    result
}

/// 마지막 목록의 id 하나를 데이터 폴더 `fonts/` 로 복사한다(업로드와 같은 검증·저장). 경로는 받지 않는다.
#[tauri::command]
pub(crate) async fn fonts_copy_pc(app: AppHandle, id: String) -> Result<PcCopyDto, AppError> {
    let started = Instant::now();
    let result = blocking(app, "fonts_copy_pc", move |app| {
        copy(&app.state::<PcFonts>(), &app.state::<FontStore>(), &id)
    })
    .await;
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(c) => {
            log::info!(target: "fonts", "copy_pc result={} bytes={} ms={ms}", c.status, c.bytes)
        }
        Err(e) => {
            log::log!(target: "fonts", e.level(), "copy_pc result=rejected {} ms={ms}", e.for_log_code())
        }
    }
    result.map(|c| c.font)
}

/// 블로킹 스레드에서 실행한다. join 실패(패닉) = E_IPC.
async fn blocking<T: Send + 'static>(
    app: AppHandle,
    cmd: &'static str,
    f: impl FnOnce(&AppHandle) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .unwrap_or_else(|e| {
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            Err(AppError::new(ErrorCode::Ipc, &[("cmd", cmd)])
                .with_cause(format!("task join failed panic={panic}")))
        })
}

/// 내장 패밀리(대소문자 무시)와 내 폰트에 이미 있는 (패밀리, 굵기)를 뺀 화면 목록.
/// 패밀리는 앞뒤 공백을 빼고 비교한다(업로드가 저장 전 trim 하는 것과 같은 규칙).
fn visible(scanned: &[PcFont], store: &FontStore) -> Vec<PcFontDto> {
    let mine = store.entries();
    scanned
        .iter()
        .filter(|f| {
            let family = f.family.trim();
            !check::is_builtin_family(family)
                && !mine
                    .iter()
                    .any(|e| e.family == family && e.weight == f.weight)
        })
        .map(|f| PcFontDto {
            id: f.id.clone(),
            family: f.family.clone(),
            weight: f.weight,
            hangul: f.hangul,
            variable: f.variable,
        })
        .collect()
}

/// 빈 값·마지막 목록에 없는 id = E_FORMAT. 같은 (패밀리, 굵기)가 이미 있으면 읽지 않고 성공.
/// 그 밖은 face 바이트를 업로드 경로(`FontStore::upload`, 덮어쓰기 아님)로 저장 — 그 사이 생긴 충돌도 성공.
fn copy(pcs: &PcFonts, store: &FontStore, id: &str) -> Result<Copied, AppError> {
    let font = pcs.find(id).ok_or_else(|| {
        AppError::new(
            ErrorCode::Format,
            &[("field", "L_FIELD_FONT"), ("example", "0123456789abcdef")],
        )
    })?;
    let done = |family, weight, status, bytes| {
        let font = PcCopyDto { family, weight };
        Ok(Copied {
            font,
            status,
            bytes,
        })
    };
    let mine = store.entries();
    if mine
        .iter()
        .any(|e| e.family == font.family.trim() && e.weight == font.weight)
    {
        return done(font.family.trim().to_owned(), font.weight, "exists", 0);
    }
    let bytes = read_face(&font)?;
    let ext = if bytes.starts_with(b"OTTO") {
        "otf"
    } else {
        "ttf"
    };
    let outcome = store.upload(&format!("{}.{ext}", font.id), &bytes, false)?;
    let (status, size) = match outcome.status {
        "conflict" => ("exists", 0),
        _ => ("saved", bytes.len()),
    };
    done(outcome.family, outcome.weight, status, size)
}

/// 먼저 열고 그 핸들로 일반 파일·크기를 다시 본다(목록 뒤 바뀌었을 수 있음). TTC 면 고른 face 만 떼어 낸다.
/// 오류의 file 은 목록 id(경로·파일 이름을 화면·로그로 보내지 않음), 원인은 io 종류만.
fn read_face(font: &PcFont) -> Result<Vec<u8>, AppError> {
    let broken = |cause: String| {
        AppError::new(ErrorCode::FileBroken, &[("file", &font.id)]).with_cause(cause)
    };
    let file = platform::open_font_file(&font.path)
        .map_err(|e| broken(format!("open kind={:?}", e.kind())))?;
    let meta = file
        .metadata()
        .map_err(|e| broken(format!("metadata kind={:?}", e.kind())))?;
    if !meta.is_file() {
        return Err(broken("not a regular file".to_owned()));
    }
    let max = check::max_upload_bytes() as u64;
    if meta.len() > max {
        return Err(check::size_error(&font.id));
    }
    let mut bytes = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| broken(format!("read kind={:?}", e.kind())))?;
    if bytes.len() as u64 > max {
        return Err(check::size_error(&font.id));
    }
    ttc_face::extract(&bytes, font.face).map_err(|e| broken(format!("ttc: {e}")))
}

#[cfg(test)]
#[path = "pc_commands_tests.rs"]
mod tests;
