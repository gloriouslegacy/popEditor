//! 입력 범위·개수·형식 검사 — spec F3. 순수 함수, 수치 한계는 `app/shared/limits.json` 에서만.
//! E_ 코드·문구는 넣지 않는다 — 앱이 [`InvalidKind`] 를 코드로, `field` 를 항목 이름으로 매핑한다.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::preset::{Brand, OutputFormat, Preset};
use crate::{asset_key, filename};

/// 컴파일 때 넣는다(파일 I/O 아님). 화면도 같은 파일을 읽는다.
const LIMITS_JSON: &str = include_str!("../../../../shared/limits.json");

/// 1인치 = 25.4mm 를 정수로 비교하려고 10배 한 값.
const MM_PER_INCH_X10: u64 = 254;

/// `limits.json` 의 키(camelCase). 글자 수는 char 단위.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Limits {
    pub preset_name_min_chars: usize,
    pub preset_name_max_chars: usize,
    pub preset_size_min_px: u32,
    pub preset_size_max_px: u32,
    pub grid_min: u32,
    pub grid_max: u32,
    pub outputs_min: usize,
    pub dpi_min: u32,
    pub dpi_max: u32,
    pub file_name_pattern_min_chars: usize,
    pub file_name_pattern_max_chars: usize,
    /// 확장자 뺀 파일 이름 상한(확장자·타일 번호 여유 포함). 경로 전체 길이는 export 몫.
    pub file_name_max_chars: usize,
    pub brand_logos_max: usize,
    pub brand_colors_max: usize,
    pub required_texts_max: usize,
    pub required_text_min_chars: usize,
    pub required_text_max_chars: usize,
    pub safe_margin_max_percent_of_side: u32,
    pub pdf_page_max_mm: u32,
}

pub(crate) fn limits() -> &'static Limits {
    static LIMITS: OnceLock<Limits> = OnceLock::new();
    LIMITS.get_or_init(|| {
        serde_json::from_str(LIMITS_JSON).expect("embedded limits.json must match Limits")
    })
}

/// 검사 실패 하나. `field` 는 JSON 경로(camelCase, 예: `grid.cols`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    pub field: &'static str,
    pub kind: InvalidKind,
}

/// 공통 오류 표와 1:1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidKind {
    /// E_REQUIRED — 빈 필수 칸.
    Required,
    /// E_RANGE — 숫자·글자 수 범위 밖(최소·최대는 앱이 limits.json 에서 읽는다).
    Range,
    /// E_TOO_MANY — 개수 상한 초과.
    TooMany,
    /// E_FORMAT — HEX(`#RRGGBB`, 소문자도 받음) 아님, 또는 로고 자산 키 형식 아님.
    Format,
    /// E_TOKEN — 알 수 없는 파일명 토큰(중괄호 뺀 이름).
    Token { name: String },
    /// E_FILENAME — 파일명에 쓸 수 없음(금지·제어 문자, 예약 이름, 끝 점/공백, 빈 결과·길이 초과).
    Filename,
    /// E_DUP_NAME — 같은 이름이 이미 있음.
    DupName,
}

/// 저장은 허용하는 경고(F3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// PDF·.ai 페이지 한 변이 상한(mm)을 넘음. `min_dpi` = 상한 안에 드는 최소 DPI.
    PdfPageTooLarge { min_dpi: u32 },
}

fn chars_kind(s: &str, min: usize, max: usize) -> Option<InvalidKind> {
    let n = s.chars().count();
    let kind = if n == 0 {
        InvalidKind::Required
    } else {
        InvalidKind::Range
    };
    (!(min..=max).contains(&n)).then_some(kind)
}

fn range_kind(v: u32, min: u32, max: u32) -> Option<InvalidKind> {
    (!(min..=max).contains(&v)).then_some(InvalidKind::Range)
}

fn margin_kind(margin: u32, side: u32, percent: u32) -> Option<InvalidKind> {
    (u64::from(margin) * 100 > u64::from(side) * u64::from(percent)).then_some(InvalidKind::Range)
}

pub(crate) fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

/// 검사 한 칸: 필드 경로와 실패 종류(없으면 통과).
type Check = (&'static str, Option<InvalidKind>);

fn invalids(checks: impl IntoIterator<Item = Check>) -> impl Iterator<Item = Invalid> {
    checks
        .into_iter()
        .filter_map(|(field, kind)| kind.map(|kind| Invalid { field, kind }))
}

/// 이름이 파일명에 그대로 들어가도 안전한지(F3 프리셋 이름·F10 프로젝트 이름).
/// 금지·제어·방향 제어 문자, Windows 예약 이름, 끝 점/공백이면 `Filename` 하나. 빈 이름은 통과(필수 검사는 호출자 몫).
pub fn validate_file_safe_name(field: &'static str, name: &str) -> Vec<Invalid> {
    invalids([(
        field,
        (!filename::is_safe_name(name)).then_some(InvalidKind::Filename),
    )])
    .collect()
}

/// 프리셋 하나의 범위·개수·형식 오류 전부. 이름 중복은 [`validate_preset_name_unique`].
/// 이름은 앞뒤 공백을 뺀 값으로 판정하고 HEX 소문자도 받는다 — 저장(E8)은 [`crate::normalize_preset`] 을
/// 먼저 불러 정규화한 값을 검사·저장한다.
pub fn validate_preset(p: &Preset) -> Vec<Invalid> {
    let l = limits();
    let name = p.name.trim();
    let name_chars = (
        "name",
        chars_kind(name, l.preset_name_min_chars, l.preset_name_max_chars),
    );
    let mut out: Vec<Invalid> = invalids([name_chars]).collect();
    out.extend(validate_file_safe_name("name", name));
    let rest = shape_checks(p, l)
        .into_iter()
        .chain(brand_checks(&p.brand, l))
        .chain(margin_checks(p, l));
    out.extend(invalids(rest));
    out
}

/// 크기·분할·출력·DPI·파일명 규칙. 규칙은 글자 수가 맞을 때만 규칙 검사(빈 규칙은 `Required` 하나).
fn shape_checks(p: &Preset, l: &Limits) -> [Check; 7] {
    let pattern = &p.file_name_pattern;
    [
        (
            "w",
            range_kind(p.w, l.preset_size_min_px, l.preset_size_max_px),
        ),
        (
            "h",
            range_kind(p.h, l.preset_size_min_px, l.preset_size_max_px),
        ),
        ("grid.cols", range_kind(p.grid.cols, l.grid_min, l.grid_max)),
        ("grid.rows", range_kind(p.grid.rows, l.grid_min, l.grid_max)),
        (
            "outputs",
            (p.outputs.len() < l.outputs_min).then_some(InvalidKind::Required),
        ),
        ("dpi", range_kind(p.dpi, l.dpi_min, l.dpi_max)),
        (
            "fileNamePattern",
            chars_kind(
                pattern,
                l.file_name_pattern_min_chars,
                l.file_name_pattern_max_chars,
            )
            .or_else(|| filename::check_rule(pattern).err()),
        ),
    ]
}

/// 브랜드 킷 개수·HEX·로고 자산 키·필수 문구 글자 수.
fn brand_checks(b: &Brand, l: &Limits) -> [Check; 6] {
    [
        (
            "brand.logos",
            (b.logos.len() > l.brand_logos_max).then_some(InvalidKind::TooMany),
        ),
        (
            "brand.logos",
            b.logos
                .iter()
                .any(|k| !asset_key::is_valid(k))
                .then_some(InvalidKind::Format),
        ),
        (
            "brand.colors",
            (b.colors.len() > l.brand_colors_max).then_some(InvalidKind::TooMany),
        ),
        (
            "brand.colors",
            b.colors
                .iter()
                .any(|c| !is_hex_color(c))
                .then_some(InvalidKind::Format),
        ),
        (
            "brand.requiredTexts",
            (b.required_texts.len() > l.required_texts_max).then_some(InvalidKind::TooMany),
        ),
        (
            "brand.requiredTexts",
            b.required_texts
                .iter()
                .find_map(|t| chars_kind(t, l.required_text_min_chars, l.required_text_max_chars)),
        ),
    ]
}

/// 안전 여백 — 각 변이 해당 변 길이의 상한 % 이하.
fn margin_checks(p: &Preset, l: &Limits) -> [Check; 4] {
    let pct = l.safe_margin_max_percent_of_side;
    [
        ("safeMargin.top", margin_kind(p.safe_margin.top, p.h, pct)),
        (
            "safeMargin.bottom",
            margin_kind(p.safe_margin.bottom, p.h, pct),
        ),
        ("safeMargin.left", margin_kind(p.safe_margin.left, p.w, pct)),
        (
            "safeMargin.right",
            margin_kind(p.safe_margin.right, p.w, pct),
        ),
    ]
}

/// 이름이 `existing`(수정 중이면 자기 자신 제외는 호출자 몫)에 있으면 `DupName`.
pub fn validate_preset_name_unique(name: &str, existing: &[&str]) -> Result<(), Invalid> {
    if existing.contains(&name) {
        return Err(Invalid {
            field: "name",
            kind: InvalidKind::DupName,
        });
    }
    Ok(())
}

/// 저장은 허용하는 경고. PDF·.ai 출력이고 긴 변 ÷ DPI × 25.4 > 상한 mm 이면 `PdfPageTooLarge`.
pub fn preset_warnings(p: &Preset) -> Vec<Warning> {
    let vector = p
        .outputs
        .iter()
        .any(|o| matches!(o, OutputFormat::Pdf | OutputFormat::Ai));
    let side_x10 = u64::from(p.w.max(p.h)) * MM_PER_INCH_X10;
    let max_mm_x10 = u64::from(limits().pdf_page_max_mm) * 10;
    let mut out = Vec::new();
    if vector && side_x10 > max_mm_x10 * u64::from(p.dpi) {
        // 긴 변 ≤ u32::MAX, 254/(상한×10) < 1 이라 u32 에 든다.
        let min_dpi = side_x10.div_ceil(max_mm_x10) as u32;
        out.push(Warning::PdfPageTooLarge { min_dpi });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Preset {
        serde_json::from_value(serde_json::json!({
            "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
            "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
            "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
            "brand": { "logos": [], "colors": [],
                "titleFont": { "family": "Pretendard", "weight": 700 },
                "bodyFont": { "family": "Pretendard", "weight": 400 },
                "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
            "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 },
            "logoAnchor": "none"
        }))
        .unwrap()
    }

    fn errors(edit: impl FnOnce(&mut Preset)) -> Vec<Invalid> {
        let mut p = sample();
        edit(&mut p);
        validate_preset(&p)
    }

    fn only(field: &'static str, kind: InvalidKind) -> Vec<Invalid> {
        vec![Invalid { field, kind }]
    }

    fn range(field: &'static str, ok: bool) -> Vec<Invalid> {
        if ok {
            vec![]
        } else {
            only(field, InvalidKind::Range)
        }
    }

    fn logo_key() -> String {
        format!("{}.png", "0123456789abcdef".repeat(4))
    }

    #[test]
    fn limits_json_parses() {
        assert_eq!(limits().preset_name_max_chars, 40);
    }

    #[test]
    fn t3_2_sample_is_valid() {
        assert_eq!(validate_preset(&sample()), vec![]);
    }

    #[test]
    fn t3_2_width_height_boundaries() {
        for (v, ok) in [(15, false), (16, true), (16384, true), (16385, false)] {
            assert_eq!(errors(|p| p.w = v), range("w", ok), "w={v}");
            assert_eq!(errors(|p| p.h = v), range("h", ok), "h={v}");
        }
    }

    #[test]
    fn t3_2_grid_boundaries() {
        for (v, ok) in [(0, false), (1, true), (8, true), (9, false)] {
            assert_eq!(errors(|p| p.grid.cols = v), range("grid.cols", ok), "{v}");
            assert_eq!(errors(|p| p.grid.rows = v), range("grid.rows", ok), "{v}");
        }
    }

    #[test]
    fn t3_2_dpi_boundaries() {
        for (v, ok) in [(71, false), (72, true), (600, true), (601, false)] {
            assert_eq!(errors(|p| p.dpi = v), range("dpi", ok), "dpi={v}");
        }
    }

    #[test]
    fn t3_2_name_and_pattern_chars() {
        let req = InvalidKind::Required;
        assert_eq!(errors(|p| p.name.clear()), only("name", req.clone()));
        assert_eq!(errors(|p| p.name = "가".repeat(40)), vec![]);
        assert_eq!(errors(|p| p.name = "가".repeat(41)), range("name", false));
        assert_eq!(
            errors(|p| p.file_name_pattern.clear()),
            only("fileNamePattern", req.clone())
        );
        assert_eq!(errors(|p| p.file_name_pattern = "가".repeat(100)), vec![]);
        assert_eq!(
            errors(|p| p.file_name_pattern = "가".repeat(101)),
            range("fileNamePattern", false)
        );
        assert_eq!(errors(|p| p.outputs.clear()), only("outputs", req));
    }

    #[test]
    fn t3_2_brand_counts_and_hex() {
        let many = InvalidKind::TooMany;
        assert_eq!(
            errors(|p| p.brand.colors = vec!["#E60012".into(); 12]),
            vec![]
        );
        assert_eq!(
            errors(|p| p.brand.colors = vec!["#E60012".into(); 13]),
            only("brand.colors", many.clone())
        );
        assert_eq!(
            errors(|p| p.brand.colors = vec!["#e60012".into(), "#aBcDeF".into()]),
            vec![]
        );
        for bad in ["E60012", "#E6001", "#E6001G", "#e6001g"] {
            assert_eq!(
                errors(|p| p.brand.colors = vec![bad.into()]),
                only("brand.colors", InvalidKind::Format),
                "{bad}"
            );
        }
        assert_eq!(
            errors(|p| p.brand.logos = vec![logo_key(); 6]),
            only("brand.logos", many.clone())
        );
        assert_eq!(errors(|p| p.brand.logos = vec![logo_key(); 5]), vec![]);
        assert_eq!(
            errors(|p| p.brand.required_texts = vec!["a".into(); 6]),
            only("brand.requiredTexts", many)
        );
        assert_eq!(
            errors(|p| p.brand.required_texts = vec![String::new()]),
            only("brand.requiredTexts", InvalidKind::Required)
        );
        assert_eq!(
            errors(|p| p.brand.required_texts = vec!["가".repeat(101)]),
            range("brand.requiredTexts", false)
        );
    }

    #[test]
    fn t3_2_safe_margin_half_of_side() {
        assert_eq!(errors(|p| p.safe_margin.top = 960), vec![]);
        assert_eq!(
            errors(|p| p.safe_margin.bottom = 961),
            range("safeMargin.bottom", false)
        );
        assert_eq!(errors(|p| p.safe_margin.right = 540), vec![]);
        assert_eq!(
            errors(|p| p.safe_margin.left = 541),
            range("safeMargin.left", false)
        );
    }

    #[test]
    fn t3_4_pattern_token_and_forbidden_char() {
        assert_eq!(
            errors(|p| p.file_name_pattern = "{project}_{size}".into()),
            only(
                "fileNamePattern",
                InvalidKind::Token {
                    name: "size".into()
                }
            )
        );
        assert_eq!(
            errors(|p| p.file_name_pattern = "{project}:{n}".into()),
            only("fileNamePattern", InvalidKind::Filename)
        );
    }

    #[test]
    fn t3_2_invalid_logo_key_is_format() {
        for bad in ["../x", "", "x.png"] {
            let logos = vec![logo_key(), bad.into()];
            let format = only("brand.logos", InvalidKind::Format);
            assert_eq!(errors(|p| p.brand.logos = logos), format, "{bad}");
        }
    }

    #[test]
    fn t3_4_name_is_trimmed_then_file_safe_checked() {
        let name = |s: &str| errors(|p| p.name = s.into());
        assert_eq!(name("   "), only("name", InvalidKind::Required));
        assert_eq!(name(&format!(" {} ", "가".repeat(40))), vec![]);
        assert_eq!(name(" nul "), only("name", InvalidKind::Filename));
        assert_eq!(name("본관/1F"), only("name", InvalidKind::Filename));
    }

    #[test]
    fn t3_3_duplicate_name() {
        let existing = ["본관 1F 세로", "별관 가로"];
        assert_eq!(
            validate_preset_name_unique("본관 1F 세로", &existing),
            Err(Invalid {
                field: "name",
                kind: InvalidKind::DupName
            })
        );
        assert_eq!(
            validate_preset_name_unique("본관 2F 세로", &existing),
            Ok(())
        );
    }

    fn warnings(w: u32, h: u32, dpi: u32, outputs: &[OutputFormat]) -> Vec<Warning> {
        let mut p = sample();
        (p.w, p.h, p.dpi, p.outputs) = (w, h, dpi, outputs.to_vec());
        preset_warnings(&p)
    }

    #[test]
    fn t3_7_pdf_page_over_5080mm_warns() {
        use OutputFormat::{Ai, Pdf, Png};
        let warn = |min_dpi| vec![Warning::PdfPageTooLarge { min_dpi }];
        // 14400px ÷ 72 × 25.4 = 5080mm 정확히 → 경고 없음, 1px 더 → 경고.
        assert_eq!(warnings(14400, 1920, 72, &[Pdf]), vec![]);
        assert_eq!(warnings(14401, 1920, 72, &[Pdf]), warn(73));
        assert_eq!(warnings(1080, 16384, 72, &[Png, Ai]), warn(82));
        assert_eq!(warnings(1080, 16384, 82, &[Pdf]), vec![]);
        assert_eq!(warnings(16384, 16384, 72, &[Png]), vec![]);
    }
}
