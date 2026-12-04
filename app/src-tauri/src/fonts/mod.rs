// fonts: 폰트 목록 명령·crate 안 폰트 바이트 진입점(명세 F11, render.md R3). 업로드·삭제·캐시는 E6b.
mod builtin;

use std::time::Instant;

use serde::Serialize;

use crate::error::AppError;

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

/// 내장 폰트 목록(패밀리별 굵기·파일). 순서 = Pretendard → Noto Sans KR.
#[tauri::command]
pub(crate) fn fonts_list() -> Result<Vec<FontFamilyDto>, AppError> {
    let started = Instant::now();
    let mut families: Vec<FontFamilyDto> = Vec::new();
    for font in builtin::fonts() {
        let idx = match families.iter().position(|f| f.family == font.family) {
            Some(i) => i,
            None => {
                families.push(FontFamilyDto {
                    family: font.family.clone(),
                    weights: Vec::new(),
                    source: "builtin",
                    files: Vec::new(),
                });
                families.len() - 1
            }
        };
        let family = &mut families[idx];
        family.weights.push(font.weight);
        family.files.push(FontFileDto {
            weight: font.weight,
            asset: format!("builtin-fonts/{}", font.file.name),
        });
    }
    for family in &mut families {
        family.weights.sort_unstable();
    }
    let ms = started.elapsed().as_millis();
    log::debug!(target: "fonts", "list families={} elapsed_ms={ms}", families.len());
    Ok(families)
}

/// 패밀리·굵기가 정확히 일치하는 폰트 바이트(render·export 용). 지금은 내장분만, 업로드분은 E6b.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "render·export(단계 4~6)가 호출할 crate 진입점")
)]
pub(crate) fn bytes(family: &str, weight: u16) -> Option<&'static [u8]> {
    builtin::fonts()
        .iter()
        .find(|f| f.family == family && f.weight == weight)
        .map(|f| f.file.data)
}

/// `popasset://builtin-fonts/<name>` 용 내장 파일 바이트. 내장 목록에 없는 이름은 None.
pub(crate) fn builtin_file(name: &str) -> Option<&'static [u8]> {
    builtin::fonts()
        .iter()
        .find(|f| f.file.name == name)
        .map(|f| f.file.data)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T11.1 내장 2종 첫 실행부터 — 데이터 폴더·업로드 없이 목록에 나온다.
    #[test]
    fn fonts_list_has_two_builtin_families_from_first_run() {
        let list = serde_json::to_value(fonts_list().expect("list")).expect("json");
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
        let data = bytes("Noto Sans KR", 700).expect("builtin bold");
        let info = popeditor_render::font_info(data).expect("parse");
        assert_eq!((info.family.as_str(), info.weight), ("Noto Sans KR", 700));
        assert!(bytes("Noto Sans KR", 500).is_none());
        assert!(bytes("BrandSans", 400).is_none());
    }

    #[test]
    fn builtin_file_finds_listed_names_only() {
        let data = builtin_file("Pretendard-Bold.otf").expect("listed");
        assert_eq!(Some(data), bytes("Pretendard", 700));
        for name in ["", "pretendard-bold.otf", "../Pretendard-Bold.otf"] {
            assert!(builtin_file(name).is_none(), "{name}");
        }
    }
}
