// presets::logos: 프리셋 로고 업로드(PNG·JPG·SVG 정리본 → `presets/assets/<sha256>.<ext>`)와
// 시작 때 참조 없는 로고 정리(명세 F3). 바이트는 raw invoke 본문으로만 받는다(경로 금지).

use std::borrow::Cow;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use std::time::Instant;

use log::Level;
use popeditor_render::{svg_clean, SvgError};
use serde::Serialize;
use tauri::http::{header, HeaderMap};
use tauri::ipc::{InvokeBody, Request};
use tauri::State;

use super::store::is_valid_id;
use super::{id6, input, Call, PresetStore};
use crate::error::{AppError, ErrorCode};
use crate::storage;

/// 업로드 헤더: 원래 파일 이름(퍼센트 인코딩 UTF-8).
const NAME_HEADER: &str = "x-file-name";
const MIB: usize = 1024 * 1024;
/// 로고 하나의 크기 상한(명세 F3 10MB).
// shortcut: limits.json 에 로고 크기 키가 없어 여기 상수, core 가 그 키를 넣으면 거기서 읽는다.
const MAX_LOGO_BYTES: usize = 10 * MIB;
const ALLOWED: &str = "png, jpg, svg";
/// `presets/` 아래 로고 폴더와, 오류 params 용 데이터 폴더 상대 경로.
const ASSETS: &str = "assets";
const ASSETS_REL: &str = "presets/assets";
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_MAGIC: &[u8] = b"\xFF\xD8\xFF";
/// SVG 엔티티 거부 때 E_FILE_BROKEN params `hint` 로 붙이는 안내 키(카탈로그).
const SVG_RESAVE_HINT: &str = "I_SVG_RESAVE";

/// 업로드 결과: 자산 키(화면은 `popasset://preset/<key>` 로 표시).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct LogoKey {
    key: String,
}

/// 로고 업로드. 본문 = 파일 바이트(raw), 헤더 = `x-file-name`. 프리셋에는 아직 넣지 않는다(저장 때 참조).
#[tauri::command]
pub(crate) async fn presets_add_logo(
    store: State<'_, PresetStore>,
    request: Request<'_>,
) -> Result<LogoKey, AppError> {
    let (name, body) = upload_args(request.headers(), request.body());
    let size = body.as_ref().map_or(0, |b| b.len());
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    let call = Call::start(
        "add_logo",
        format!("name={name:?} ext={ext:?} bytes={size}"),
    );
    let result = body.and_then(|bytes| add(&store.dir.join(ASSETS), &name, bytes));
    call.finish(Level::Info, result, |k| format!("key={:?}", &k.key[..12]))
}

/// 시작 때 1회(boot setup, 잠금 안): 읽을 수 있는 프리셋 어디에도 참조되지 않은 `presets/assets/<키>` 를 지운다.
/// 프리셋 파일 하나라도 못 읽으면 로고를 잘못 지우지 않게 건너뛴다(WARN). 키 형식 밖 파일·폴더·`.tmp` 는 그대로.
pub(crate) fn cleanup_logos(store: &PresetStore) {
    let started = Instant::now();
    let _guard = store.lock();
    let result =
        referenced(store).and_then(|keys| remove_unreferenced(&store.dir.join(ASSETS), &keys));
    let ms = started.elapsed().as_millis();
    match result {
        Ok(removed) => {
            log::info!(target: "presets", "logo cleanup result=ok removed={removed} ms={ms}")
        }
        Err(reason) => {
            log::warn!(target: "presets", "logo cleanup skipped reason={reason} ms={ms}")
        }
    }
}

/// 헤더·본문 → (정리한 원래 이름, 바이트). 이름을 못 읽으면 `?`. `content-length` 10MB 초과 = E_FILE_SIZE
/// (본문 길이는 check 가 다시 봄). JSON 본문·이름 없음·이름 디코딩 실패 = E_FILE_TYPE.
fn upload_args<'a>(
    headers: &HeaderMap,
    body: &'a InvokeBody,
) -> (String, Result<&'a [u8], AppError>) {
    let name = headers
        .get(NAME_HEADER)
        .and_then(|v| v.to_str().ok())
        .and_then(percent_decode)
        .filter(|n| !n.is_empty())
        .map(|n| input::clean_name(&n));
    let file = name.clone().unwrap_or_else(|| "?".to_owned());
    // shortcut: IPC 가 본문을 이미 다 받은 뒤의 검사라 메모리 사용은 못 막음, 스트리밍 업로드가 생기면 그 앞단으로 옮긴다.
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    let bytes = match body {
        _ if declared.is_some_and(|n| n > MAX_LOGO_BYTES as u64) => Err(size_error(&file)),
        InvokeBody::Raw(bytes) if name.is_some() => Ok(bytes.as_slice()),
        _ => Err(type_error(&file)),
    };
    (file, bytes)
}

/// 검사 뒤 `dir` 에 sha256 키로 저장(svg 는 정리본). 쓰기 실패 = E_SAVE(params 는 상대 경로).
fn add(dir: &Path, name: &str, bytes: &[u8]) -> Result<LogoKey, AppError> {
    let (ext, data) = check(name, bytes)?;
    // put_asset 이 원인·절대 경로를 이미 ERROR 로 남김 — 여기서는 화면용 상대 경로로만 바꾼다.
    let key = storage::put_asset(dir, &data, ext)
        .map_err(|_| AppError::new(ErrorCode::Save, &[("path", ASSETS_REL)]))?;
    let key = key.as_str().to_owned();
    Ok(LogoKey { key })
}

/// 순서: 크기 → 확장자·매직 → PNG/JPEG 헤더 크기 | SVG 정리. 통과하면 (저장 확장자, 저장할 바이트).
fn check<'a>(name: &str, bytes: &'a [u8]) -> Result<(&'static str, Cow<'a, [u8]>), AppError> {
    if bytes.len() > MAX_LOGO_BYTES {
        return Err(size_error(name));
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    let (ext, magic) = match ext.as_deref().unwrap_or_default() {
        "png" => ("png", PNG_MAGIC),
        "jpg" | "jpeg" => ("jpg", JPEG_MAGIC),
        "svg" => {
            let cleaned = svg_clean(bytes).map_err(|e| svg_error(name, &e))?;
            return Ok(("svg", Cow::Owned(cleaned)));
        }
        _ => return Err(type_error(name)),
    };
    if !bytes.starts_with(magic) {
        return Err(type_error(name));
    }
    // shortcut: 헤더의 가로·세로만 확인하고 픽셀 수 상한은 보지 않음, 단계 5 렌더(디코드) 때 상한을 둔다.
    match imagesize::blob_size(bytes) {
        Ok(size) if size.width > 0 && size.height > 0 => Ok((ext, Cow::Borrowed(bytes))),
        other => {
            log::debug!(target: "presets", "logo header unreadable name={name:?} result={other:?}");
            Err(broken(name))
        }
    }
}

/// SvgError → E_FILE_SIZE(TooLarge) · E_FILE_BROKEN + hint(Entity) · E_FILE_BROKEN(나머지).
fn svg_error(name: &str, e: &SvgError) -> AppError {
    log::debug!(target: "presets", "logo svg rejected name={name:?} err={e}");
    match e {
        SvgError::TooLarge { .. } => size_error(name),
        SvgError::Entity => AppError::new(
            ErrorCode::FileBroken,
            &[("file", name), ("hint", SVG_RESAVE_HINT)],
        ),
        _ => broken(name),
    }
}

fn size_error(name: &str) -> AppError {
    let limit = (MAX_LOGO_BYTES / MIB).to_string();
    AppError::new(ErrorCode::FileSize, &[("file", name), ("limit", &limit)])
}

fn type_error(name: &str) -> AppError {
    AppError::new(ErrorCode::FileType, &[("file", name), ("allowed", ALLOWED)])
}

fn broken(name: &str) -> AppError {
    AppError::new(ErrorCode::FileBroken, &[("file", name)])
}

/// 모든 프리셋 파일의 brand.logos 키. 폴더·항목·프리셋 하나라도 못 읽으면 Err(사유).
fn referenced(store: &PresetStore) -> Result<HashSet<String>, String> {
    let entries = match fs::read_dir(&store.dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(HashSet::new()),
        Err(e) => return Err(format!("presets dir kind={:?} err={e}", e.kind())),
    };
    let mut keys = HashSet::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("presets entry kind={:?} err={e}", e.kind()))?;
        let name = entry.file_name();
        let id = name.to_str().and_then(|n| n.strip_suffix(".json"));
        let Some(id) = id.filter(|id| is_valid_id(id)) else {
            continue;
        };
        // read 가 손상 사유를 WARN 으로 남긴다.
        let preset = store
            .read(id)
            .map_err(|_| format!("preset unreadable id={:?}", id6(id)))?;
        keys.extend(preset.into_iter().flat_map(|p| p.brand.logos));
    }
    Ok(keys)
}

/// `dir` 안 키 형식(png·jpg·svg) 일반 파일 중 `keys` 에 없는 것을 지운다. 지운 수. 개별 삭제 실패는 WARN 한 줄.
fn remove_unreferenced(dir: &Path, keys: &HashSet<String>) -> Result<usize, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(format!("assets dir kind={:?} err={e}", e.kind())),
    };
    let (mut removed, mut failed) = (0, Vec::new());
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                failed.push(format!("entry: {:?}", e.kind()));
                continue;
            }
        };
        let name = entry.file_name();
        let is_key =
            |k: &&str| popeditor_core::asset_key::is_valid(k) && storage::allowed_ext("preset", k);
        let Some(key) = name.to_str().filter(is_key) else {
            continue;
        };
        if keys.contains(key) || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        match fs::remove_file(entry.path()) {
            Ok(()) => removed += 1,
            Err(e) => failed.push(format!("{}: {:?}", &key[..12], e.kind())),
        }
    }
    if !failed.is_empty() {
        log::warn!(target: "presets", "logo cleanup remove failed count={} files={failed:?}", failed.len());
    }
    Ok(removed)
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

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::presets::parse;
    use crate::presets::store::save;
    use crate::presets::store::tests::{with, TempDir};

    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><script>alert(1)</script><rect width="5" height="5"/></svg>"#;

    /// 가로 2·세로 3 PNG 헤더(시그니처 + IHDR).
    fn png() -> Vec<u8> {
        let ihdr = [0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0, 2, 0, 0, 0, 3];
        [PNG_MAGIC, &ihdr, &[8, 6, 0, 0, 0], &[0; 4]].concat()
    }

    /// 가로 2·세로 3 JPEG 헤더(SOI + SOF0).
    fn jpg() -> Vec<u8> {
        let sof = [0xFF, 0xC0, 0, 17, 8, 0, 3, 0, 2, 3];
        [&[0xFF, 0xD8][..], &sof, &[0; 15]].concat()
    }

    fn file_type(file: &str) -> AppError {
        AppError::new(ErrorCode::FileType, &[("file", file), ("allowed", ALLOWED)])
    }

    fn sha_key(bytes: &[u8], ext: &str) -> String {
        let hash: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        format!("{hash}.{ext}")
    }

    #[test]
    fn png_jpg_svg_are_stored_by_sha256_key_and_svg_is_cleaned() {
        let tmp = TempDir::new("logos_ok");
        let dir = tmp.0.join(ASSETS_REL);
        for (name, bytes, ext) in [("a.PNG", png(), "png"), ("b.jpeg", jpg(), "jpg")] {
            let key = add(&dir, name, &bytes).unwrap().key;
            assert_eq!(key, sha_key(&bytes, ext), "{name}");
            assert_eq!(fs::read(dir.join(&key)).unwrap(), bytes);
        }
        let cleaned = svg_clean(SVG.as_bytes()).unwrap();
        assert!(!String::from_utf8_lossy(&cleaned).contains("script"));
        let key = add(&dir, "logo.svg", SVG.as_bytes()).unwrap().key;
        assert_eq!(key, sha_key(&cleaned, "svg"));
        assert_eq!(fs::read(dir.join(&key)).unwrap(), cleaned);
    }

    #[test]
    fn gif_or_magic_mismatch_is_e_file_type() {
        assert_eq!(check("a.gif", b"GIF89a").unwrap_err(), file_type("a.gif"));
        assert_eq!(check("noext", &png()).unwrap_err(), file_type("noext"));
        assert_eq!(check("a.png", &jpg()).unwrap_err(), file_type("a.png"));
        assert_eq!(check("a.jpg", &png()).unwrap_err(), file_type("a.jpg"));
    }

    #[test]
    fn over_10mb_is_e_file_size_before_type_check() {
        let size = AppError::new(ErrorCode::FileSize, &[("file", "big.gif"), ("limit", "10")]);
        let big = vec![0u8; MAX_LOGO_BYTES + 1];
        assert_eq!(check("big.gif", &big).unwrap_err(), size);
        let mut edge = png();
        edge.resize(MAX_LOGO_BYTES, 0);
        assert!(check("edge.png", &edge).is_ok());
    }

    #[test]
    fn unreadable_png_header_is_e_file_broken() {
        let broken = AppError::new(ErrorCode::FileBroken, &[("file", "a.png")]);
        assert_eq!(check("a.png", &png()[..12]).unwrap_err(), broken);
        let zero_width = [&png()[..16], &[0; 4], &png()[20..]].concat();
        assert_eq!(check("a.png", &zero_width).unwrap_err(), broken);
    }

    #[test]
    fn svg_with_entity_is_e_file_broken_with_resave_hint() {
        let svg =
            r#"<!DOCTYPE svg [<!ENTITY a "x">]><svg xmlns="http://www.w3.org/2000/svg">&a;</svg>"#;
        let params = [("file", "e.svg"), ("hint", "I_SVG_RESAVE")];
        let err = AppError::new(ErrorCode::FileBroken, &params);
        assert_eq!(check("e.svg", svg.as_bytes()).unwrap_err(), err);
        let broken = AppError::new(ErrorCode::FileBroken, &[("file", "p.svg")]);
        assert_eq!(check("p.svg", &png()).unwrap_err(), broken);
    }

    #[test]
    fn upload_args_cleans_name_and_rejects_large_content_length_or_json() {
        let mut headers = HeaderMap::new();
        let body = InvokeBody::Raw(png());
        assert_eq!(
            upload_args(&headers, &body),
            ("?".to_owned(), Err(file_type("?")))
        );
        headers.insert(
            NAME_HEADER,
            "%EB%A1%9C%EA%B3%A0%E2%80%AE.png".parse().unwrap(),
        );
        let (name, bytes) = upload_args(&headers, &body);
        assert_eq!((name.as_str(), bytes), ("로고?.png", Ok(&png()[..])));
        let json = InvokeBody::Json(json!({ "path": "C:/x.png" }));
        assert_eq!(upload_args(&headers, &json).1, Err(file_type("로고?.png")));
        headers.insert(header::CONTENT_LENGTH, (MAX_LOGO_BYTES + 1).into());
        let size = [("file", "로고?.png"), ("limit", "10")];
        let err = AppError::new(ErrorCode::FileSize, &size);
        assert_eq!(upload_args(&headers, &body).1, Err(err));
    }

    /// 프리셋 하나가 로고 `kept` 를 참조하는 저장소 + 로고 폴더(참조·미참조·형식 밖 파일·폴더·tmp).
    fn setup(tmp: &TempDir) -> (PresetStore, Vec<String>) {
        let store = PresetStore::new(&tmp.0);
        let dir = store.dir.join(ASSETS);
        let kept = add(&dir, "a.png", &png()).unwrap().key;
        let gone = add(&dir, "b.jpg", &jpg()).unwrap().key;
        let (id, p) = parse(with("로고", "/brand/logos", json!([kept]))).unwrap();
        save(&store, id, p).unwrap();
        let folder = sha_key(b"folder", "png");
        fs::create_dir(dir.join(&folder)).unwrap();
        let others = ["notes.txt".to_owned(), format!("{gone}.1-0.tmp"), folder];
        for name in &others[..2] {
            fs::write(dir.join(name), b"x").unwrap();
        }
        (store, [vec![kept, gone], others.to_vec()].concat())
    }

    #[test]
    fn cleanup_removes_only_unreferenced_key_files() {
        let tmp = TempDir::new("logos_cleanup");
        let (store, names) = setup(&tmp);
        cleanup_logos(&store);
        let dir = store.dir.join(ASSETS);
        assert!(dir.join(&names[0]).is_file(), "referenced logo kept");
        assert!(!dir.join(&names[1]).exists(), "unreferenced logo removed");
        for name in &names[2..] {
            assert!(dir.join(name).exists(), "{name} kept");
        }
    }

    #[test]
    fn cleanup_is_skipped_when_any_preset_is_corrupt() {
        let tmp = TempDir::new("logos_corrupt");
        let (store, names) = setup(&tmp);
        fs::write(store.dir.join("aaaaaaaaaaaaaaaa.json"), b"{broken").unwrap();
        cleanup_logos(&store);
        for name in &names {
            assert!(store.dir.join(ASSETS).join(name).exists(), "{name} kept");
        }
    }
}
