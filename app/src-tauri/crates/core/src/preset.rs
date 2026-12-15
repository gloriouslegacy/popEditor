//! 프리셋 저장 형식 — design-format.md F3. 범위 검사는 validate 에서 한다.

use serde::{Deserialize, Serialize};

use crate::migrate::{Format, Step};
use crate::validate::limits;
use crate::FontRef;

/// `presets/<id>.json` 한 개. 방향은 저장하지 않고 w·h 로 계산한다.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    /// 형식 버전(F6). 없으면 역직렬화 실패.
    pub v: u32,
    /// 16 hex.
    pub id: String,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub grid: Grid,
    pub outputs: Vec<OutputFormat>,
    pub dpi: u32,
    pub color_space: ColorSpace,
    pub file_name_pattern: String,
    pub brand: Brand,
    pub safe_margin: SafeMargin,
    pub logo_anchor: LogoAnchor,
}

impl Format for Preset {
    const STEPS: &'static [Step] = &[];
}

/// 비디오월 분할 열·행.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Grid {
    pub cols: u32,
    pub rows: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Png,
    Jpg,
    Pdf,
    Ai,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum ColorSpace {
    Srgb,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Brand {
    /// 자산 키(F4).
    pub logos: Vec<String>,
    /// `#RRGGBB`
    pub colors: Vec<String>,
    pub title_font: FontRef,
    pub body_font: FontRef,
    pub required_texts: Vec<String>,
    pub required_text_placement: RequiredTextPlacement,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum RequiredTextPlacement {
    BottomMargin,
    BesideLogo,
}

/// 안전 여백, px.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SafeMargin {
    pub top: u32,
    pub bottom: u32,
    pub left: u32,
    pub right: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum LogoAnchor {
    None,
    Tl,
    Tr,
    Bl,
    Br,
    Bc,
}

/// 저장 전 정규화(F3): 이름 앞뒤 공백 제거, HEX 대문자. 저장(E8)은 이것을 부른 뒤
/// `validate_preset` 을 통과한 값만 저장한다.
pub fn normalize_preset(p: &mut Preset) {
    p.name = p.name.trim().to_string();
    for c in &mut p.brand.colors {
        c.make_ascii_uppercase();
    }
}

/// 복제 이름(F3): `<이름><suffix_one>`, 이미 있으면 `suffix_nth` 의 `{n}` 을 2, 3… 으로 채워 붙인다.
/// 접미사 글은 호출자가 화면 언어로 넘긴다(F14). 이름 상한(char)을 넘으면 원 이름 끝을 잘라 맞춘다.
/// 비교는 중복 검사와 같이 trim·소문자.
pub fn copy_name(name: &str, existing: &[&str], suffix_one: &str, suffix_nth: &str) -> String {
    let max = limits().preset_name_max_chars;
    let key = |s: &str| s.trim().to_lowercase();
    let taken: Vec<String> = existing.iter().map(|s| key(s)).collect();
    let mut i = 1;
    loop {
        let suffix = if i == 1 {
            suffix_one.to_string()
        } else {
            suffix_nth.replace("{n}", &i.to_string())
        };
        let keep = max.saturating_sub(suffix.chars().count());
        let candidate: String = name.chars().take(keep).chain(suffix.chars()).collect();
        if !taken.contains(&key(&candidate)) {
            return candidate;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ko_copy(name: &str, existing: &[&str]) -> String {
        copy_name(name, existing, " 복사본", " 복사본 {n}")
    }

    #[test]
    fn t3_5_copy_name_appends_suffix() {
        assert_eq!(ko_copy("본관 1F 세로", &[]), "본관 1F 세로 복사본");
        assert_eq!(copy_name("Hall", &[], " copy", " copy {n}"), "Hall copy");
    }

    #[test]
    fn t3_5_copy_name_numbers_duplicates() {
        let existing = ["본관 1F 세로 복사본", "본관 1F 세로 복사본 2"];
        assert_eq!(ko_copy("본관 1F 세로", &existing), "본관 1F 세로 복사본 3");
        assert_eq!(
            ko_copy("본관 1F 세로", &existing[1..]),
            "본관 1F 세로 복사본"
        );
        let en = copy_name("Hall", &["Hall copy"], " copy", " copy {n}");
        assert_eq!(en, "Hall copy 2");
    }

    #[test]
    fn t3_5_copy_name_compares_trimmed_case_insensitive() {
        assert_eq!(ko_copy("Hall", &["Hall", "hall 복사본"]), "Hall 복사본 2");
        assert_eq!(
            ko_copy("Hall", &[" HALL 복사본 2 ", "hall 복사본"]),
            "Hall 복사본 3"
        );
    }

    #[test]
    fn t3_5_copy_name_truncates_to_max_chars() {
        let max = limits().preset_name_max_chars;
        let long = "가".repeat(max);
        let copy = ko_copy(&long, &[]);
        assert_eq!(copy.chars().count(), max);
        assert!(copy.ends_with(" 복사본"));
        let second = ko_copy(&long, &[copy.as_str()]);
        assert_eq!(second.chars().count(), max);
        assert!(second.ends_with(" 복사본 2"));
    }

    #[test]
    fn t3_2_normalize_trims_name_and_uppercases_hex() {
        let mut p: Preset = serde_json::from_value(serde_json::json!({
            "v": 1, "id": "0123456789abcdef", "name": "  본관 1F 세로 ", "w": 1080, "h": 1920,
            "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
            "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
            "brand": { "logos": [], "colors": ["#e60012", "#Ab12cD"],
                "titleFont": { "family": "Pretendard", "weight": 700 },
                "bodyFont": { "family": "Pretendard", "weight": 400 },
                "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
            "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 },
            "logoAnchor": "none"
        }))
        .unwrap();
        assert_eq!(crate::validate_preset(&p), vec![]);
        normalize_preset(&mut p);
        assert_eq!(p.name, "본관 1F 세로");
        assert_eq!(p.brand.colors, ["#E60012", "#AB12CD"]);
    }

    #[test]
    fn preset_reads_as_current_format() {
        let json = serde_json::json!({
            "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
            "grid": { "cols": 1, "rows": 1 }, "outputs": ["png", "pdf"], "dpi": 72,
            "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
            "brand": { "logos": [], "colors": ["#E60012"],
                "titleFont": { "family": "Pretendard", "weight": 700 },
                "bodyFont": { "family": "Pretendard", "weight": 400 },
                "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
            "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 },
            "logoAnchor": "none"
        });
        let loaded = crate::migrate::read::<Preset>(json.clone()).unwrap();
        assert_eq!(loaded.migrated_from, None);
        assert_eq!(serde_json::to_value(&loaded.value).unwrap(), json);
    }
}
