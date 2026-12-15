// assets: 첨부 가져오기(명세 F5) — 형식·크기·개수 검사 뒤 tmp(`<데이터>/tmp/assets/<sha256>.<ext>`)에 보관하고
// 원래 이름·mime·픽셀 크기는 메모리 맵(TmpAssets)에만 둔다. 바이트는 raw invoke 본문으로만 받는다(경로 금지).
mod clipboard;
mod image;
mod pdf;
mod pdf_child;
mod pdfium;

pub use pdf_child::child_main as pdf_child_main;

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use popeditor_core::AssetInfo;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::http::HeaderMap;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager};

use crate::error::{AppError, ErrorCode};
use crate::storage::{self, tmp};

/// 업로드 헤더: 원래 파일 이름(퍼센트 인코딩 UTF-8).
const NAME_HEADER: &str = "x-file-name";
const MIB: usize = 1024 * 1024;
// shortcut: 화면에서 첨부를 빼는 명령이 없어(F5 에 없음) 요청당 10개는 jobs 경계에서만 세고 여기는 tmp 안전 상한만
// (새 키만 셈), 빼기 명령이나 limits.json 키가 생기면 다시 본다.
const TMP_MAX: usize = 50;
const ALLOWED: &str = "png, jpg, svg, pdf, ai";
/// 업로드 파일 이름 상한(char).
const NAME_MAX_CHARS: usize = 255;
/// 오류 params 용 데이터 폴더 상대 경로.
const TMP_REL: &str = "tmp/assets";
/// 그리지 못한 PDF/.ai(참고만)의 mime.
const PDF_MIME: &str = "application/pdf";

/// 첨부 형식 하나(baseline D4, V2): 확장자(소문자)·크기 상한·검사와 저장할 그림. None = 저장할 그림 없음(참고만).
trait Importer: Sync {
    fn exts(&self) -> &'static [&'static str];
    fn max_bytes(&self) -> usize;
    fn convert<'a>(
        &self,
        name: &str,
        ext: &str,
        bytes: &'a [u8],
    ) -> Result<Option<Asset<'a>>, AppError>;
}

const IMPORTERS: [&dyn Importer; 2] = [&image::Images, &pdf::Pdfs];

/// 검사를 통과해 tmp 에 쓸 그림: 저장 확장자(png·jpg·svg)·mime·바이트·픽셀 크기.
struct Asset<'a> {
    ext: &'static str,
    mime: &'static str,
    bytes: Cow<'a, [u8]>,
    w: u32,
    h: u32,
}

/// 가져오기 결과. key 가 없으면 PDF/.ai 첫 페이지를 그리지 못해 참고만(화면이 카드에 알림).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct Imported {
    key: Option<String>,
    name: String,
    mime: String,
    w: u32,
    h: u32,
}

/// tmp 첨부 메타(boot manage): 자산 키 → 원래 이름·mime·크기. 쓰기·비우기는 락 안에서 직렬화한다.
pub(crate) struct TmpAssets {
    data_dir: PathBuf,
    map: Mutex<HashMap<String, AssetInfo>>,
    /// 변환은 동시에 1건만. 메타 락과 별개라 조회·비우기는 변환을 기다리지 않는다.
    convert: Mutex<()>,
}

impl TmpAssets {
    pub(crate) fn new(data_dir: &Path) -> Self {
        let (data_dir, map) = (data_dir.to_path_buf(), Mutex::default());
        let convert = Mutex::default();
        Self {
            data_dir,
            map,
            convert,
        }
    }

    /// jobs 의 첨부 조회: 키의 메타와 tmp 파일 경로. 이 앱이 가져온 키가 아니면 None.
    pub(crate) fn get(&self, key: &str) -> Option<(AssetInfo, PathBuf)> {
        let map = self.lock();
        let i = map.get(key)?;
        let info = AssetInfo {
            name: i.name.clone(),
            mime: i.mime.clone(),
            w: i.w,
            h: i.h,
        };
        Some((info, tmp::tmp_assets_dir(&self.data_dir).join(key)))
    }

    /// `<데이터>/tmp` 와 메타를 비운다(시작·종료·화면 이탈). 지우기가 실패해도 메타는 비운다(남은 파일을 가리키지 않게).
    pub(crate) fn clear(&self) -> Result<(), AppError> {
        let mut map = self.lock();
        map.clear();
        tmp::clear_tmp(&self.data_dir)
    }

    /// 다른 모듈 테스트가 tmp 를 채울 때: 가져오기 한 번, 키를 돌려준다.
    #[cfg(test)]
    pub(crate) fn import_for_test(&self, name: &str, bytes: &[u8]) -> Option<String> {
        import(self, name, bytes).expect("test import").key
    }

    /// 이미 있는 키면 쓰지 않고 먼저 올린 이름 그대로 → 안전 상한(새 키만 셈) → put_asset → 메타.
    fn store(&self, name: &str, a: &Asset) -> Result<Imported, AppError> {
        // put_asset 과 같은 키(`<sha256>.<ext>`). 해시는 메타 락 밖에서.
        let hash = Sha256::digest(a.bytes.as_ref());
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        let key = format!("{hex}.{}", a.ext);
        let imported = |key: String, name: &str| Imported {
            key: Some(key),
            name: name.to_owned(),
            mime: a.mime.to_owned(),
            w: a.w,
            h: a.h,
        };
        let mut map = self.lock();
        if let Some(i) = map.get(&key) {
            return Ok(imported(key, &i.name));
        }
        if map.len() >= TMP_MAX {
            let n = TMP_MAX.to_string();
            let err = AppError::new(ErrorCode::TooMany, &[("field", "attachments"), ("n", &n)]);
            return Err(err.with_cause(format!("tmp holds {}", map.len())));
        }
        let dir = tmp::tmp_assets_dir(&self.data_dir);
        let key = storage::put_asset(&dir, &a.bytes, a.ext).map_err(|e| {
            AppError::new(ErrorCode::Save, &[("path", TMP_REL)]).with_cause(e.for_log())
        })?;
        let info = AssetInfo {
            name: name.to_owned(),
            mime: a.mime.to_owned(),
            w: a.w,
            h: a.h,
        };
        map.insert(key.as_str().to_owned(), info);
        Ok(imported(key.as_str().to_owned(), name))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, AssetInfo>> {
        self.map.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 첨부 하나 가져오기. 본문 = 파일 바이트(raw), 헤더 = `x-file-name`. 실패는 그 파일만 거부한다.
#[tauri::command]
pub(crate) async fn assets_import(
    app: AppHandle,
    request: Request<'_>,
) -> Result<Imported, AppError> {
    let (name, body) = upload_args(request.headers(), request.body());
    let size = body.as_ref().map_or(0, |b| b.len());
    let ctx = format!("name={name:?} bytes={size}");
    let bytes = match body {
        Ok(bytes) => bytes.to_vec(),
        Err(e) => return finish("import", &ctx, Instant::now(), Err(e), |_| String::new()),
    };
    let ok = |v: &Imported| {
        let key = v.key.as_deref().map_or("none", |k| &k[..12]);
        format!("key={key} mime={} w={} h={}", v.mime, v.w, v.h)
    };
    blocking(app, "import", ctx, move |t| import(t, &name, &bytes), ok).await
}

/// 클립보드 첨부(명세 F5): 인자는 남은 자리 수·다음 그림 번호·그림 기본 이름의 언어(F14), 내용은 백엔드가 OS
/// 클립보드에서 읽는다.
#[tauri::command]
pub(crate) async fn assets_paste(
    app: AppHandle,
    remaining: i64,
    next_index: i64,
    language: String,
) -> Result<clipboard::Pasted, AppError> {
    let ctx = format!("remaining={remaining} next_index={next_index} language={language:?}");
    let paste = move |t: &TmpAssets| {
        clipboard::paste(t, clipboard::read_os, remaining, next_index, &language)
    };
    blocking(app, "paste", ctx, paste, clipboard::Pasted::summary).await
}

/// tmp 비우기(생성 화면 이탈).
#[tauri::command]
pub(crate) async fn assets_clear_tmp(app: AppHandle) -> Result<(), AppError> {
    let none = |_: &()| String::new();
    blocking(app, "clear_tmp", String::new(), TmpAssets::clear, none).await
}

/// 확장자로 형식 → 크기 → 형식별 검사·변환 → tmp 저장. 확장자 밖 = E_FILE_TYPE, 상한 초과 = E_FILE_SIZE.
fn import(tmp: &TmpAssets, name: &str, bytes: &[u8]) -> Result<Imported, AppError> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    let ext = ext.unwrap_or_default();
    let importer = IMPORTERS.iter().find(|i| i.exts().contains(&ext.as_str()));
    let Some(importer) = importer else {
        return Err(type_error(name));
    };
    if bytes.len() > importer.max_bytes() {
        return Err(size_error(name, importer.max_bytes()));
    }
    // 변환(디코드·그리기)은 동시에 1건만, 메타 락은 잡지 않고 기다린다.
    let _one = tmp.convert.lock().unwrap_or_else(PoisonError::into_inner);
    let imported = match importer.convert(name, &ext, bytes)? {
        Some(a) => tmp.store(name, &a)?,
        None => Imported {
            key: None,
            name: name.to_owned(),
            mime: PDF_MIME.to_owned(),
            w: 0,
            h: 0,
        },
    };
    Ok(imported)
}

/// 블로킹 스레드에서 실행하고 종단 한 줄(성공 INFO, 실패 `e.level()`·원인, baseline D6-1). 패닉 = E_IPC.
async fn blocking<T, F>(
    app: AppHandle,
    op: &'static str,
    ctx: String,
    f: F,
    ok: impl FnOnce(&T) -> String,
) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce(&TmpAssets) -> Result<T, AppError> + Send + 'static,
{
    let started = Instant::now();
    let result = tauri::async_runtime::spawn_blocking(move || f(&app.state::<TmpAssets>()))
        .await
        .unwrap_or_else(|e| {
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            let cmd = format!("assets_{op}");
            Err(AppError::new(ErrorCode::Ipc, &[("cmd", &cmd)])
                .with_cause(format!("task join failed panic={panic}")))
        });
    finish(op, &ctx, started, result, ok)
}

fn finish<T>(
    op: &str,
    ctx: &str,
    started: Instant,
    result: Result<T, AppError>,
    ok: impl FnOnce(&T) -> String,
) -> Result<T, AppError> {
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(v) => log::info!(target: "assets", "{op} result=ok {ctx} {} ms={ms}", ok(v)),
        Err(e) => {
            log::log!(target: "assets", e.level(), "{op} result=rejected {ctx} {} ms={ms}", e.for_log())
        }
    }
    result
}

/// 헤더·본문 → (정리한 원래 이름, 바이트). 이름을 못 읽으면 `?`. JSON 본문·이름 없음·디코딩 실패 = E_FILE_TYPE.
fn upload_args<'a>(
    headers: &HeaderMap,
    body: &'a InvokeBody,
) -> (String, Result<&'a [u8], AppError>) {
    let name = headers
        .get(NAME_HEADER)
        .and_then(|v| v.to_str().ok())
        .and_then(percent_decode)
        .filter(|n| !n.is_empty())
        .map(|n| clean_name(&n));
    let file = name.clone().unwrap_or_else(|| "?".to_owned());
    // shortcut: IPC 가 본문을 이미 다 받은 뒤의 검사라 메모리 사용은 못 막음, 스트리밍 업로드가 생기면 그 앞단으로 옮긴다.
    let bytes = match body {
        InvokeBody::Raw(bytes) if name.is_some() => Ok(bytes.as_slice()),
        _ => Err(type_error(&file).with_cause("no raw body or file name")),
    };
    (file, bytes)
}

/// 제어(Cc)·서식(Cf, 예 U+202E) 문자 → `?`, 255자까지(메타·오류 params·로그용, 경로 조립에는 쓰지 않음).
fn clean_name(name: &str) -> String {
    let hidden = |c: char| c.is_control() || is_format(c);
    let safe = name.chars().map(|c| if hidden(c) { '?' } else { c });
    safe.take(NAME_MAX_CHARS).collect()
}

/// 유니코드 일반 분류 Cf(서식 문자, Unicode 16 표). 표준 라이브러리에 분류 조회가 없어 직접 둔다.
fn is_format(c: char) -> bool {
    matches!(c,
        '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}' | '\u{890}'..='\u{891}'
        | '\u{8E2}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}'
        | '\u{110BD}' | '\u{110CD}' | '\u{13430}'..='\u{1343F}' | '\u{1BCA0}'..='\u{1BCA3}'
        | '\u{1D173}'..='\u{1D17A}' | '\u{E0001}' | '\u{E0020}'..='\u{E007F}')
}

/// `%XX` 퍼센트 인코딩(encodeURIComponent)을 UTF-8 문자열로. 잘못된 인코딩은 None.
fn percent_decode(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.bytes();
    let hex = |b: Option<u8>| char::from(b?).to_digit(16);
    while let Some(b) = bytes.next() {
        out.push(match b {
            b'%' => (hex(bytes.next())? * 16 + hex(bytes.next())?) as u8,
            _ => b,
        });
    }
    String::from_utf8(out).ok()
}

fn size_error(name: &str, max: usize) -> AppError {
    let limit = (max / MIB).to_string();
    AppError::new(ErrorCode::FileSize, &[("file", name), ("limit", &limit)])
}

fn type_error(name: &str) -> AppError {
    AppError::new(ErrorCode::FileType, &[("file", name), ("allowed", ALLOWED)])
}

fn broken(name: &str) -> AppError {
    AppError::new(ErrorCode::FileBroken, &[("file", name)])
}

fn too_many(max: usize, cause: &str) -> AppError {
    let n = max.to_string();
    let params = [("field", "L_FIELD_ATTACH"), ("n", n.as_str())];
    AppError::new(ErrorCode::TooMany, &params).with_cause(cause)
}

fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
