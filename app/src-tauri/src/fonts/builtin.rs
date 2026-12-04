// fonts::builtin: 내장 폰트 6종 `include_bytes!`(render.md R3). 패밀리·굵기는 파일 이름이 아니라 font_info(name·OS/2)에서 얻는다.

use std::sync::OnceLock;

use popeditor_render::font_info;

pub(super) struct BuiltinFile {
    /// `resources/fonts/` 안 파일 이름 = `popasset://builtin-fonts/<name>` 키.
    pub(super) name: &'static str,
    pub(super) data: &'static [u8],
}

pub(super) struct BuiltinFont {
    pub(super) family: String,
    pub(super) weight: u16,
    pub(super) file: &'static BuiltinFile,
}

macro_rules! builtin_files {
    ($($name:literal),+ $(,)?) => {
        [$(BuiltinFile { name: $name, data: include_bytes!(concat!("../../resources/fonts/", $name)) },)+]
    };
}

/// 순서 = 목록 순서(Pretendard → Noto Sans KR, R2 대체 순서와 같음).
static FILES: [BuiltinFile; 6] = builtin_files![
    "Pretendard-Regular.otf",
    "Pretendard-Medium.otf",
    "Pretendard-Bold.otf",
    "Pretendard-Black.otf",
    "NotoSansKR-Regular.otf",
    "NotoSansKR-Bold.otf",
];

/// 내장 폰트 목록(첫 호출 때 한 번 파싱).
pub(super) fn fonts() -> &'static [BuiltinFont] {
    static FONTS: OnceLock<Vec<BuiltinFont>> = OnceLock::new();
    FONTS.get_or_init(|| {
        FILES
            .iter()
            .map(|file| {
                // 빌드에 박힌 고정 바이트라 실패는 런타임 입력이 아니라 빌드 결함 — 테스트가 막는다.
                let info = font_info(file.data).expect("builtin font must parse");
                BuiltinFont {
                    family: info.family,
                    weight: info.weight,
                    file,
                }
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_info_matches_expected_family_and_weight() {
        let expected = [
            ("Pretendard-Regular.otf", "Pretendard", 400),
            ("Pretendard-Medium.otf", "Pretendard", 500),
            ("Pretendard-Bold.otf", "Pretendard", 700),
            ("Pretendard-Black.otf", "Pretendard", 900),
            ("NotoSansKR-Regular.otf", "Noto Sans KR", 400),
            ("NotoSansKR-Bold.otf", "Noto Sans KR", 700),
        ];
        let got: Vec<_> = fonts()
            .iter()
            .map(|f| (f.file.name, f.family.as_str(), f.weight))
            .collect();
        assert_eq!(got, expected);
    }
}
