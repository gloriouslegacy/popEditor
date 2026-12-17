//! 폰트 바이트 → 패밀리·굵기·기울임·포함 허용 여부(render.md R3, 명세 F11).

use std::fmt;
use ttf_parser::name::Names;
use ttf_parser::{name_id, Face, FaceParsingError, Language, Permissions};

/// PDF 포함 방식(OS/2 fsType 해석).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Embedding {
    /// 서브셋 포함 가능.
    Allowed,
    /// 제한 라이선스(0x0002)·서브셋 금지(0x0100)·비트맵 전용(0x0200)·해석 불가 → 글리프를 윤곽선 경로로 그린다.
    Outline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontInfo {
    /// 타이포그래픽 패밀리(name ID 16), 없으면 패밀리(ID 1). 영어(미국) 이름 우선.
    pub family: String,
    /// OS/2 usWeightClass(없으면 400).
    pub weight: u16,
    /// 기울임(italic) 또는 사체(oblique).
    pub italic: bool,
    pub embedding: Embedding,
}

/// 앱 크레이트가 E_FILE_BROKEN 으로 매핑한다.
#[derive(Debug)]
pub enum FontError {
    /// TTF/OTF 로 읽을 수 없다.
    Parse(FaceParsingError),
    /// name 테이블에 읽을 수 있는 패밀리 이름이 없다.
    NoFamily,
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "font parse failed: {e}"),
            Self::NoFamily => f.write_str("font has no family name"),
        }
    }
}

impl std::error::Error for FontError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(e) => Some(e),
            Self::NoFamily => None,
        }
    }
}

/// 컬렉션(TTC)이면 첫 번째 face 를 읽는다.
pub fn font_info(bytes: &[u8]) -> Result<FontInfo, FontError> {
    let face = Face::parse(bytes, 0).map_err(FontError::Parse)?;
    let family = family(face.names()).ok_or(FontError::NoFamily)?;
    let allowed = face
        .permissions()
        .is_some_and(|p| p != Permissions::Restricted)
        && face.is_outline_embedding_allowed()
        && face.is_subsetting_allowed();
    Ok(FontInfo {
        family,
        weight: face.weight().to_number(),
        italic: face.is_italic() || face.is_oblique(),
        embedding: if allowed {
            Embedding::Allowed
        } else {
            Embedding::Outline
        },
    })
}

/// 업로드 폰트(F11)와 PC 폰트(F20 font_scan)가 같은 패밀리 이름 규칙을 쓴다.
pub(crate) fn family(names: Names<'_>) -> Option<String> {
    [name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY]
        .into_iter()
        .find_map(|id| family_name(names, id))
}

fn family_name(names: Names<'_>, id: u16) -> Option<String> {
    let names: Vec<_> = names.into_iter().filter(|n| n.name_id == id).collect();
    let decoded = |english: bool| {
        names
            .iter()
            .filter(|n| !english || n.language() == Language::English_UnitedStates)
            .filter_map(|n| n.to_string())
            .map(|s| s.trim().to_string())
            .find(|s| !s.is_empty())
    };
    decoded(true).or_else(|| decoded(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! builtin {
        ($file:literal) => {
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../resources/fonts/",
                $file
            ))
        };
    }

    fn check(bytes: &[u8], family: &str, weight: u16) {
        let info = font_info(bytes).unwrap();
        assert_eq!(info.family, family);
        assert_eq!(info.weight, weight);
        assert!(!info.italic);
        assert_eq!(info.embedding, Embedding::Allowed);
    }

    #[test]
    fn builtin_pretendard() {
        check(builtin!("Pretendard-Regular.otf"), "Pretendard", 400);
        check(builtin!("Pretendard-Medium.otf"), "Pretendard", 500);
        check(builtin!("Pretendard-Bold.otf"), "Pretendard", 700);
        check(builtin!("Pretendard-Black.otf"), "Pretendard", 900);
    }

    #[test]
    fn builtin_noto_sans_kr() {
        check(builtin!("NotoSansKR-Regular.otf"), "Noto Sans KR", 400);
        check(builtin!("NotoSansKR-Bold.otf"), "Noto Sans KR", 700);
    }

    #[test]
    fn broken_bytes_are_err() {
        assert!(matches!(font_info(b""), Err(FontError::Parse(_))));
        assert!(matches!(
            font_info(b"not a font at all"),
            Err(FontError::Parse(_))
        ));
        let truncated = &builtin!("Pretendard-Regular.otf")[..64];
        assert!(font_info(truncated).is_err());
    }

    /// OS/2 fsType 를 바꾼 사본 — 제한(0x0002)·서브셋 금지(0x0100)·비트맵 전용(0x0200)은 윤곽선.
    #[test]
    fn fs_type_restricted_or_bitmap_only_is_outline() {
        let src = builtin!("Pretendard-Regular.otf");
        for fs_type in [0x0002u16, 0x0100, 0x0200] {
            let mut bytes = src.to_vec();
            let at = table_offset(&bytes, b"OS/2") + 8;
            patch(&mut bytes, at, fs_type);
            assert_eq!(font_info(&bytes).unwrap().embedding, Embedding::Outline);
        }
    }

    /// fsType 비트가 섞이면(0x0006 = 제한+미리보기·인쇄) ttf-parser 는 OS/2 규격대로 읽는다:
    /// 버전 2 이하는 "가장 관대한 비트를 쓴다" → 미리보기·인쇄 → 포함 허용,
    /// 버전 3 이상은 "비트 1~3 은 하나만" 위반 → 해석 불가(None) → 윤곽선(안전한 쪽). 둘 다 의도.
    #[test]
    fn fs_type_mixed_bits_follow_os2_version() {
        for (version, expected) in [(2u16, Embedding::Allowed), (4, Embedding::Outline)] {
            let mut bytes = builtin!("Pretendard-Regular.otf").to_vec();
            let os2 = table_offset(&bytes, b"OS/2");
            patch(&mut bytes, os2, version);
            patch(&mut bytes, os2 + 8, 0x0006);
            assert_eq!(font_info(&bytes).unwrap().embedding, expected, "v{version}");
        }
    }

    /// name ID 16 을 쓰지 않는 ID 로 바꾸면 ID 1 로 대체, OS/2 굵기·fsSelection 기울임 반영.
    #[test]
    fn patched_name_weight_and_italic() {
        let mut bytes = builtin!("Pretendard-Medium.otf").to_vec();
        let name = table_offset(&bytes, b"name");
        for i in 0..be16(&bytes, name + 2) as usize {
            let id_at = name + 6 + i * 12 + 6;
            if be16(&bytes, id_at) == name_id::TYPOGRAPHIC_FAMILY {
                patch(&mut bytes, id_at, 0x0100);
            }
        }
        let os2 = table_offset(&bytes, b"OS/2");
        patch(&mut bytes, os2 + 4, 300);
        let fs_selection = be16(&bytes, os2 + 62);
        patch(&mut bytes, os2 + 62, fs_selection | 1);
        let info = font_info(&bytes).unwrap();
        assert_eq!(info.family, "Pretendard Medium");
        assert_eq!(info.weight, 300);
        assert!(info.italic);
    }

    /// 패밀리 이름 레코드(ID 1·16)를 모두 쓰지 않는 ID 로 바꾸면 NoFamily.
    #[test]
    fn missing_family_name_is_no_family() {
        let mut bytes = builtin!("Pretendard-Regular.otf").to_vec();
        let name = table_offset(&bytes, b"name");
        for i in 0..be16(&bytes, name + 2) as usize {
            let id_at = name + 6 + i * 12 + 6;
            if matches!(
                be16(&bytes, id_at),
                name_id::FAMILY | name_id::TYPOGRAPHIC_FAMILY
            ) {
                patch(&mut bytes, id_at, 0x0100);
            }
        }
        assert!(matches!(font_info(&bytes), Err(FontError::NoFamily)));
    }

    fn be16(font: &[u8], at: usize) -> u16 {
        u16::from_be_bytes([font[at], font[at + 1]])
    }

    fn patch(font: &mut [u8], at: usize, value: u16) {
        font[at..at + 2].copy_from_slice(&value.to_be_bytes());
    }

    /// 테이블 디렉터리에서 테이블 시작 위치(체크섬은 ttf-parser 가 보지 않음).
    fn table_offset(font: &[u8], tag: &[u8; 4]) -> usize {
        (0..be16(font, 4) as usize)
            .map(|i| &font[12 + i * 16..28 + i * 16])
            .find(|rec| &rec[..4] == tag)
            .map(|rec| u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]) as usize)
            .unwrap()
    }
}
