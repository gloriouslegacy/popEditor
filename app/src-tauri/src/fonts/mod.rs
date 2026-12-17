// fonts: 폰트 목록·업로드·삭제 명령과 crate 안 폰트 바이트 진입점(명세 F11, render.md R3·R5).
mod builtin;
mod cache;
mod check;
mod layout;
mod pc;
mod pc_commands;
mod store;

use std::time::Instant;

use serde::Serialize;
use tauri::http::{header, HeaderMap};
use tauri::ipc::{InvokeBody, Request};
use tauri::State;

use crate::error::{AppError, ErrorCode};
pub(crate) use layout::*; // fonts_layout(+ tauri 명령 매크로)·layout_bundle·LayoutBundle·UsedFont
pub(crate) use pc::PcFonts;
pub(crate) use pc_commands::*; // fonts_list_pc·fonts_copy_pc(+ tauri 명령 매크로)
pub(crate) use store::FontStore;
use store::UploadOutcome;

/// 업로드 헤더: 원래 파일 이름(퍼센트 인코딩 UTF-8)·덮어쓰기(`1` 이면 교체).
const NAME_HEADER: &str = "x-file-name";
const OVERWRITE_HEADER: &str = "x-overwrite";

/// 화면용 폰트 패밀리(앱 명령 DTO). 파일 경로가 아니라 `popasset://` 상대 키만 보낸다.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FontFamilyDto {
    family: String,
    /// 오름차순.
    weights: Vec<u16>,
    source: &'static str,
    files: Vec<FontFileDto>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FontFileDto {
    weight: u16,
    /// `popasset://` 뒤의 상대 키(예: `builtin-fonts/Pretendard-Regular.otf`).
    asset: String,
}

/// 폰트 목록. 내장(Pretendard → Noto Sans KR) 다음 업로드분(index 순), 패밀리별로 굵기·파일을 모은다.
#[tauri::command]
pub(crate) fn fonts_list(store: State<'_, FontStore>) -> Result<Vec<FontFamilyDto>, AppError> {
    let started = Instant::now();
    let families = list(&store);
    let ms = started.elapsed().as_millis();
    log::debug!(target: "fonts", "list families={} elapsed_ms={ms}", families.len());
    Ok(families)
}

fn list(store: &FontStore) -> Vec<FontFamilyDto> {
    let uploads = store.entries();
    let builtin = builtin::fonts().iter().map(|f| {
        let asset = format!("builtin-fonts/{}", f.file.name);
        (f.family.as_str(), f.weight, "builtin", asset)
    });
    let uploaded = uploads.iter().map(|e| {
        (
            e.family.as_str(),
            e.weight,
            "upload",
            format!("fonts/{}", e.key),
        )
    });
    let mut families: Vec<FontFamilyDto> = Vec::new();
    for (name, weight, source, asset) in builtin.chain(uploaded) {
        let idx = match families
            .iter()
            .position(|f| f.family == name && f.source == source)
        {
            Some(i) => i,
            None => {
                families.push(FontFamilyDto {
                    family: name.to_owned(),
                    weights: Vec::new(),
                    source,
                    files: Vec::new(),
                });
                families.len() - 1
            }
        };
        let family = &mut families[idx];
        family.weights.push(weight);
        family.files.push(FontFileDto { weight, asset });
    }
    for family in &mut families {
        family.weights.sort_unstable();
    }
    families
}

/// 폰트 업로드. 본문 = 파일 바이트(raw), 헤더 = `x-file-name`·`x-overwrite`. 경로는 받지 않는다.
/// 같은 패밀리·굵기가 있고 덮어쓰기가 아니면 `{status:"conflict"}`(오류 아님).
#[tauri::command]
pub(crate) async fn fonts_upload(
    store: State<'_, FontStore>,
    request: Request<'_>,
) -> Result<UploadOutcome, AppError> {
    let started = Instant::now();
    // 인자 거부면 비어 있음(오류 params 에 정리한 파일 이름이 들어 있다).
    let mut ctx = String::new();
    let result =
        upload_args(request.headers(), request.body()).and_then(|(name, overwrite, bytes)| {
            ctx = format!(" bytes={} overwrite={overwrite} name={name:?}", bytes.len());
            store.upload(&name, bytes, overwrite)
        });
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(o) => {
            log::info!(target: "fonts", "upload result={} family={:?} weight={}{ctx} ms={ms}", o.status, o.family, o.weight)
        }
        Err(e) => {
            log::log!(target: "fonts", e.level(), "upload result=rejected{ctx} {} ms={ms}", e.for_log())
        }
    }
    result
}

/// 업로드 폰트 삭제. 내장 패밀리면 E_READONLY, 없는 항목은 그대로 성공.
#[tauri::command]
pub(crate) fn fonts_delete(
    store: State<'_, FontStore>,
    family: String,
    weight: u16,
) -> Result<(), AppError> {
    let started = Instant::now();
    let result = store.delete(&family, weight);
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(found) => {
            log::info!(target: "fonts", "delete result={} family={family:?} weight={weight} ms={ms}", if *found { "deleted" } else { "absent" })
        }
        Err(e) => {
            log::log!(target: "fonts", e.level(), "delete result=rejected family={family:?} weight={weight} {} ms={ms}", e.for_log())
        }
    }
    result.map(|_| ())
}

/// 헤더·본문 → (정리한 원래 이름, 덮어쓰기, 바이트). `content-length` 30MB 초과 = E_FILE_SIZE(본문 길이는
/// store 가 다시 검사). JSON 본문·이름 없음·이름 디코딩 실패 = E_FILE_TYPE.
fn upload_args<'a>(
    headers: &HeaderMap,
    body: &'a InvokeBody,
) -> Result<(String, bool, &'a [u8]), AppError> {
    let name = headers
        .get(NAME_HEADER)
        .and_then(|v| v.to_str().ok())
        .and_then(percent_decode)
        .filter(|n| !n.is_empty())
        .map(|n| check::clean_name(&n));
    // shortcut: IPC 가 본문을 이미 다 받은 뒤의 검사라 메모리 사용은 못 막음, 스트리밍 업로드가 생기면 그 앞단으로 옮긴다.
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|n| n > check::max_upload_bytes() as u64) {
        return Err(check::size_error(name.as_deref().unwrap_or("?")));
    }
    let overwrite = headers.get(OVERWRITE_HEADER).is_some_and(|v| v == "1");
    match (name, body) {
        (Some(name), InvokeBody::Raw(bytes)) => Ok((name, overwrite, bytes)),
        (name, _) => {
            let file = name.as_deref().unwrap_or("?");
            let params = [("file", file), ("allowed", check::ALLOWED)];
            Err(AppError::new(ErrorCode::FileType, &params))
        }
    }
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

/// `popasset://builtin-fonts/<name>` 용 내장 파일 바이트. 내장 목록에 없는 이름은 None.
pub(crate) fn builtin_file(name: &str) -> Option<&'static [u8]> {
    builtin::fonts()
        .iter()
        .find(|f| f.file.name == name)
        .map(|f| f.file.data)
}

/// 내장 폰트 바이트 전부(목록 순서, 첫 항목 = Pretendard Regular) — 출력의 SVG 글자용(F9).
pub(crate) fn builtin_data() -> Vec<&'static [u8]> {
    builtin::fonts().iter().map(|f| f.file.data).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::check::tests::renamed;
    use crate::fonts::store::tests::TempDir;

    fn empty_store() -> FontStore {
        FontStore::new(&std::env::temp_dir().join("popeditor-fonts-none"))
    }

    /// T11.1 내장 2종 첫 실행부터 — 데이터 폴더·업로드 없이 목록에 나온다.
    #[test]
    fn fonts_list_has_two_builtin_families_from_first_run() {
        let list = serde_json::to_value(list(&empty_store())).expect("json");
        let expected = serde_json::json!([
            {
                "family": "Pretendard",
                "weights": [400, 500, 700, 900],
                "source": "builtin",
                "files": [
                    { "weight": 400, "asset": "builtin-fonts/Pretendard-Regular.otf" },
                    { "weight": 500, "asset": "builtin-fonts/Pretendard-Medium.otf" },
                    { "weight": 700, "asset": "builtin-fonts/Pretendard-Bold.otf" },
                    { "weight": 900, "asset": "builtin-fonts/Pretendard-Black.otf" },
                ],
            },
            {
                "family": "Noto Sans KR",
                "weights": [400, 700],
                "source": "builtin",
                "files": [
                    { "weight": 400, "asset": "builtin-fonts/NotoSansKR-Regular.otf" },
                    { "weight": 700, "asset": "builtin-fonts/NotoSansKR-Bold.otf" },
                ],
            },
        ]);
        assert_eq!(list, expected);
    }

    #[test]
    fn bytes_returns_builtin_file_for_exact_match_only() {
        let store = empty_store();
        let data = store.bytes("Noto Sans KR", 700).expect("builtin bold");
        let info = popeditor_render::font_info(&data).expect("parse");
        assert_eq!((info.family.as_str(), info.weight), ("Noto Sans KR", 700));
        assert!(store.bytes("Noto Sans KR", 500).is_none());
        assert!(store.bytes("BrandSans", 400).is_none());
    }

    #[test]
    fn list_appends_upload_families_after_builtin() {
        let tmp = TempDir::new("list");
        let store = FontStore::new(&tmp.0);
        let font = renamed("Pretendard-Bold.otf", "Pretendard", "BrandSans1");
        store.upload("b.otf", &font, false).expect("upload");
        let key = store.entries()[0].key.clone();
        let families = serde_json::to_value(list(&store)).expect("json");
        let expected = serde_json::json!({
            "family": "BrandSans1",
            "weights": [700],
            "source": "upload",
            "files": [{ "weight": 700, "asset": format!("fonts/{key}") }],
        });
        assert_eq!(families.as_array().map(Vec::len), Some(3));
        assert_eq!(families[2], expected);
    }

    #[test]
    fn upload_args_reads_raw_body_and_headers() {
        let mut headers = HeaderMap::new();
        let body = InvokeBody::Raw(b"OTTO".to_vec());
        let file_type = |file| {
            let params = [("file", file), ("allowed", "ttf, otf")];
            Err(AppError::new(ErrorCode::FileType, &params))
        };
        assert_eq!(upload_args(&headers, &body), file_type("?"));
        let encoded = "%EB%B8%8C%EB%9E%9C%EB%93%9C%20Sans.otf";
        headers.insert(NAME_HEADER, encoded.parse().unwrap());
        let expected = ("브랜드 Sans.otf".to_owned(), false, &b"OTTO"[..]);
        assert_eq!(upload_args(&headers, &body), Ok(expected.clone()));
        headers.insert(OVERWRITE_HEADER, "1".parse().unwrap());
        assert_eq!(
            upload_args(&headers, &body),
            Ok((expected.0, true, expected.2))
        );
        let json = InvokeBody::Json(serde_json::json!({ "path": "C:/x.otf" }));
        assert_eq!(upload_args(&headers, &json), file_type("브랜드 Sans.otf"));
        for bad in ["%E", "%zz", "%FF"] {
            assert_eq!(percent_decode(bad), None, "{bad}");
        }
    }

    #[test]
    fn t11_3_upload_args_cleans_name_and_rejects_large_content_length() {
        let mut headers = HeaderMap::new();
        let body = InvokeBody::Raw(b"OTTO".to_vec());
        headers.insert(NAME_HEADER, "a%E2%80%AEb%0A.otf".parse().unwrap());
        let cleaned = ("a?b?.otf".to_owned(), false, &b"OTTO"[..]);
        assert_eq!(upload_args(&headers, &body), Ok(cleaned));
        let long = "%EA%B0%80".repeat(300);
        headers.insert(NAME_HEADER, long.parse().unwrap());
        let (name, _, _) = upload_args(&headers, &body).expect("long name");
        assert_eq!(name.chars().count(), 255);
        headers.insert(NAME_HEADER, "big.otf".parse().unwrap());
        let limit = check::max_upload_bytes();
        headers.insert(header::CONTENT_LENGTH, limit.into());
        assert!(upload_args(&headers, &body).is_ok());
        headers.insert(header::CONTENT_LENGTH, (limit + 1).into());
        let err = AppError::new(ErrorCode::FileSize, &[("file", "big.otf"), ("limit", "30")]);
        assert_eq!(upload_args(&headers, &body), Err(err));
    }

    #[test]
    fn builtin_file_finds_listed_names_only() {
        let data = builtin_file("Pretendard-Bold.otf").expect("listed");
        let store = empty_store();
        assert_eq!(Some(data), store.bytes("Pretendard", 700).as_deref());
        for name in ["", "pretendard-bold.otf", "../Pretendard-Bold.otf"] {
            assert!(builtin_file(name).is_none(), "{name}");
        }
    }
}
