// fonts::check: 업로드 입력 검증 — 크기·확장자·매직, 패밀리 이름 규칙, 파일 이름 정리(명세 F11).

use popeditor_render::{font_info, FontInfo};

use super::builtin;
use crate::error::{AppError, ErrorCode};

/// 업로드 폰트 크기 상한(명세 F11 30MB).
// shortcut: limits.json 에 `fontUploadMaxBytes` 가 없어 fonts 안 상수, core 가 그 키를 넣으면 거기서 읽는다.
pub(super) const MAX_UPLOAD_BYTES: usize = 30 * 1024 * 1024;
const MIB: usize = 1024 * 1024;
/// sfnt 매직: TrueType 1.0 · CFF OpenType · Apple TrueType.
const MAGICS: [&[u8]; 3] = [b"\x00\x01\x00\x00", b"OTTO", b"true"];
pub(super) const ALLOWED: &str = "ttf, otf";
const MAX_FAMILY_CHARS: usize = 64;
const MAX_NAME_CHARS: usize = 255;

pub(super) fn size_error(name: &str) -> AppError {
    let limit = (MAX_UPLOAD_BYTES / MIB).to_string();
    AppError::new(ErrorCode::FileSize, &[("file", name), ("limit", &limit)])
}

/// 크기 → 확장자(ttf·otf)와 sfnt 매직. 통과하면 소문자 확장자.
fn check_file(name: &str, bytes: &[u8]) -> Result<String, AppError> {
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err(size_error(name));
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    let magic = bytes.get(..4).is_some_and(|m| MAGICS.contains(&m));
    if !magic || !matches!(ext.as_str(), "ttf" | "otf") {
        return Err(AppError::new(
            ErrorCode::FileType,
            &[("file", name), ("allowed", ALLOWED)],
        ));
    }
    Ok(ext)
}

/// 검증 순서: 크기 → 확장자·매직 → font_info → 패밀리 이름 규칙 → 내장 패밀리.
/// 통과하면 (소문자 확장자, 패밀리를 trim 한 폰트 정보).
pub(super) fn font(name: &str, bytes: &[u8]) -> Result<(String, FontInfo), AppError> {
    let ext = check_file(name, bytes)?;
    let broken = || AppError::new(ErrorCode::FileBroken, &[("file", name)]);
    let mut info = font_info(bytes).map_err(|e| broken().with_cause(format!("parse: {e}")))?;
    info.family = info.family.trim().to_owned();
    if !valid_family(&info.family) {
        return Err(broken().with_cause(format!("family={:?}", info.family)));
    }
    if is_builtin_family(&info.family) {
        return Err(AppError::new(ErrorCode::ReadOnly, &[]));
    }
    Ok((ext, info))
}

/// 내장 패밀리 이름과 같은가(대소문자 무시).
pub(super) fn is_builtin_family(family: &str) -> bool {
    let family = family.to_lowercase();
    builtin::fonts()
        .iter()
        .any(|f| f.family.to_lowercase() == family)
}

/// 제어 문자 또는 포맷·bidi·제로폭 문자(화면에서 보이지 않거나 글 방향을 바꿈).
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// 패밀리 이름 규칙(trim 뒤 값에 적용): 비지 않음·64자 이하·숨은 문자 없음.
pub(super) fn valid_family(family: &str) -> bool {
    !family.is_empty()
        && family.chars().count() <= MAX_FAMILY_CHARS
        && !family.chars().any(is_hidden)
}

/// 업로드 파일 이름 정리: 숨은 문자 → `?`, 255자(char)까지.
pub(super) fn clean_name(name: &str) -> String {
    name.chars()
        .map(|c| if is_hidden(c) { '?' } else { c })
        .take(MAX_NAME_CHARS)
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// 내장 폰트 사본의 name 테이블(UTF-16BE)·CFF(ASCII) 안 `from` 을 같은 길이 `to` 로 바꾼다.
    pub(in crate::fonts) fn renamed(file: &str, from: &str, to: &str) -> Vec<u8> {
        assert_eq!(from.len(), to.len());
        let utf16 = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(u16::to_be_bytes).collect() };
        let mut out = builtin_data(file).to_vec();
        for (f, t) in [(from.into(), to.into()), (utf16(from), utf16(to))] {
            let f: Vec<u8> = f;
            let mut at = 0;
            while let Some(p) = out[at..].windows(f.len()).position(|w| w == f) {
                out[at + p..at + p + f.len()].copy_from_slice(&t);
                at += p + f.len();
            }
        }
        out
    }

    pub(in crate::fonts) fn builtin_data(file: &str) -> &'static [u8] {
        builtin::fonts()
            .iter()
            .find(|f| f.file.name == file)
            .expect("builtin file")
            .file
            .data
    }

    /// 업로드 테스트 폰트 A·B: 서로 다른 바이트, 같은 패밀리 `BrandSans1`·굵기 400.
    pub(in crate::fonts) fn brand_fonts() -> (Vec<u8>, Vec<u8>) {
        let a = renamed("Pretendard-Regular.otf", "Pretendard", "BrandSans1");
        let b = renamed("NotoSansKR-Regular.otf", "Noto Sans KR", "BrandSans1  ");
        for data in [&a, &b] {
            let info = font_info(data).expect("renamed font parses");
            assert_eq!((info.family.as_str(), info.weight), ("BrandSans1", 400));
        }
        (a, b)
    }

    #[test]
    fn t11_3_broken_font_is_e_file_broken() {
        let (a, _) = brand_fonts();
        let broken = Err(AppError::new(ErrorCode::FileBroken, &[("file", "x.otf")]));
        assert_eq!(font("x.otf", &a[..64]).map(|_| ()), broken);
        let junk = [b"OTTO".as_slice(), &[0u8; 100]].concat();
        let err = font("x.otf", &junk).map(|_| ()).expect_err("junk");
        assert_eq!(Err(err.clone()), broken);
        assert_eq!(err.level(), log::Level::Info, "upload input, not a fault");
        assert!(err.cause().is_some_and(|c| c.starts_with("parse:")));
    }

    #[test]
    fn t11_3_over_30mb_is_e_file_size_before_type_check() {
        let big = vec![0u8; MAX_UPLOAD_BYTES + 1];
        let err = AppError::new(ErrorCode::FileSize, &[("file", "big.otf"), ("limit", "30")]);
        assert_eq!(font("big.otf", &big).map(|_| ()), Err(err));
    }

    #[test]
    fn t11_3_upload_family_with_control_char_is_e_file_broken() {
        let bell = renamed("Pretendard-Regular.otf", "Pretendard", "BrandSans\u{7}");
        assert_eq!(font_info(&bell).expect("parses").family, "BrandSans\u{7}");
        let broken = Err(AppError::new(ErrorCode::FileBroken, &[("file", "b.otf")]));
        assert_eq!(font("b.otf", &bell).map(|_| ()), broken);
        let err = font("b.otf", &bell).expect_err("bell");
        assert_eq!(err.cause(), Some(r#"family="BrandSans\u{7}""#));
    }

    #[test]
    fn t11_3_family_with_hidden_chars_empty_or_over_64_is_rejected() {
        assert!(valid_family("BrandSans"));
        assert!(valid_family(&"가".repeat(64)));
        let bad = [
            String::new(),
            "Brand\u{200B}".into(),
            "Brand\u{202E}snaS".into(),
            "Brand\u{2066}Sans".into(),
            "\u{FEFF}Brand".into(),
            "Brand\nSans".into(),
            "a".repeat(65),
        ];
        for family in &bad {
            assert!(!valid_family(family), "{family:?}");
        }
    }

    #[test]
    fn clean_name_replaces_hidden_chars_and_truncates_to_255_chars() {
        assert_eq!(clean_name("a\u{202E}b\u{200B}\n.otf"), "a?b??.otf");
        assert_eq!(clean_name("브랜드 Sans.otf"), "브랜드 Sans.otf");
        let long = clean_name(&"가".repeat(300));
        assert_eq!(long.chars().count(), 255);
    }
}
