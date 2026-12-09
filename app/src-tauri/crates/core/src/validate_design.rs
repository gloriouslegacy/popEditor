//! 시안 검증 — spec 공통 "시안"·F8 입력 범위, design-format.md F2(ID 형식·유일, 색 HEX, path 길이)·F3(canvas == 프리셋)·F4(자산 키).
//! 순수 함수, 수치 한계는 `app/shared/limits.json` 에서만. 오류는 [`Invalid`] 계열을 그대로 쓴다.

use std::collections::HashSet;

use crate::limits::Limits;
use crate::validate::is_hex_color;
use crate::{asset_key, Design, ElementKind, Geom, Invalid, InvalidKind, Preset};

/// from_ai.rs·conform.rs 가 이 이름으로 쓴다.
pub(crate) use crate::limits::get as design_limits;

/// path `d` 에 SVG 경로 글자(명령·숫자·부호·지수·쉼표·스페이스·탭·줄바꿈)만 있는지. 문법은 보지 않는다.
pub(crate) fn is_path_charset(d: &str) -> bool {
    d.chars()
        .all(|c| c.is_ascii_digit() || "MmLlHhVvCcSsQqTtAaZz.-+eE, \t\r\n".contains(c))
}

/// 시안 하나의 범위·불변식 오류 전부. 같은 필드는 요소 여럿이 어겨도 하나만 낸다.
/// `field` 는 `canvas.w`·`elements`(개수)·`elements.<속성>`(어느 요소든) 형태.
pub fn validate_design(d: &Design, preset: &Preset) -> Vec<Invalid> {
    let l = design_limits();
    common_checks(d, preset, l)
        .into_iter()
        .chain(text_checks(d, l))
        .chain(image_checks(d, l))
        .chain(style_checks(d, l))
        .filter(|(_, _, failed)| *failed)
        .map(|(field, kind, _)| Invalid { field, kind })
        .collect()
}

/// `(필드, 종류, 실패)` 한 항목.
type Check = (&'static str, InvalidKind, bool);

/// canvas == 프리셋, 요소 개수·ID 형식·유일, 모든 요소의 위치·크기·회전.
fn common_checks(d: &Design, preset: &Preset, l: &Limits) -> [Check; 10] {
    use InvalidKind::{DupName, Format, Range, TooMany};
    let els = &d.elements;
    let pos = l.element_pos_min_px..=l.element_pos_max_px;
    let size = l.element_size_min_px..=l.element_size_max_px;
    let rotation = l.element_rotation_min_deg..l.element_rotation_max_deg;
    let is_id =
        |id: &str| id.len() == 8 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let mut ids = HashSet::new();
    [
        ("canvas.w", Range, d.canvas.w != preset.w),
        ("canvas.h", Range, d.canvas.h != preset.h),
        ("elements", TooMany, els.len() > l.elements_max),
        ("elements.id", Format, !els.iter().all(|e| is_id(&e.id))),
        (
            "elements.id",
            DupName,
            !els.iter().all(|e| ids.insert(&e.id)),
        ),
        ("elements.x", Range, els.iter().any(|e| !pos.contains(&e.x))),
        ("elements.y", Range, els.iter().any(|e| !pos.contains(&e.y))),
        (
            "elements.w",
            Range,
            els.iter().any(|e| !size.contains(&e.w)),
        ),
        (
            "elements.h",
            Range,
            els.iter().any(|e| !size.contains(&e.h)),
        ),
        (
            "elements.rotation",
            Range,
            els.iter().any(|e| !rotation.contains(&e.rotation)),
        ),
    ]
}

/// 텍스트 요소의 글자 크기·글자 수·줄 간격.
fn text_checks(d: &Design, l: &Limits) -> [Check; 3] {
    use InvalidKind::Range;
    let text_size = l.text_size_min_px..=l.text_size_max_px;
    let line_height = l.line_height_min..=l.line_height_max;
    let texts = || {
        d.elements.iter().filter_map(|e| match &e.kind {
            ElementKind::Text(t) => Some(t),
            _ => None,
        })
    };
    [
        (
            "elements.size",
            Range,
            texts().any(|t| !text_size.contains(&t.size)),
        ),
        (
            "elements.text",
            Range,
            texts().any(|t| t.text.chars().count() > l.text_max_chars),
        ),
        (
            "elements.lineHeight",
            Range,
            texts().any(|t| !line_height.contains(&t.line_height)),
        ),
    ]
}

/// 이미지 요소의 자산 키 형식·AI 설명 글자 수.
fn image_checks(d: &Design, l: &Limits) -> [Check; 2] {
    use InvalidKind::{Format, Range};
    let images = || {
        d.elements.iter().filter_map(|e| match &e.kind {
            ElementKind::Image(i) => Some(i),
            _ => None,
        })
    };
    [
        (
            "elements.src",
            Format,
            images().any(|i| i.src.as_deref().is_some_and(|k| !asset_key::is_valid(k))),
        ),
        (
            "elements.aiNote",
            Range,
            images().any(|i| {
                i.ai_note
                    .as_ref()
                    .is_some_and(|n| n.chars().count() > l.image_note_max_chars)
            }),
        ),
    ]
}

/// 색 HEX(E_FORMAT, 소문자는 저장 때 대문자로 정규화)와 path `d` 길이·글자. `(필드, 종류, 실패)`.
fn style_checks(d: &Design, l: &Limits) -> [Check; 6] {
    use InvalidKind::{Format, Range};
    let bad = |c: &str| !is_hex_color(c);
    let shapes = || {
        d.elements.iter().filter_map(|e| match &e.kind {
            ElementKind::Shape(s) => Some(s),
            _ => None,
        })
    };
    let long_path =
        |g: &Geom| matches!(g, Geom::Path { d } if d.chars().count() > l.path_d_max_chars);
    let bad_path = |g: &Geom| matches!(g, Geom::Path { d } if !is_path_charset(d));
    [
        ("canvas.background", Format, bad(&d.canvas.background)),
        (
            "elements.color",
            Format,
            d.elements
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Text(t) if bad(&t.color))),
        ),
        (
            "elements.fill",
            Format,
            shapes().any(|s| s.fill.as_deref().is_some_and(bad)),
        ),
        (
            "elements.stroke.color",
            Format,
            shapes().any(|s| s.stroke.as_ref().is_some_and(|k| bad(&k.color))),
        ),
        ("elements.d", Range, shapes().any(|s| long_path(&s.geom))),
        ("elements.d", Format, shapes().any(|s| bad_path(&s.geom))),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const BASIC: &str = include_str!("../../../../shared/fixtures/design/v1/basic.json");

    fn preset() -> Preset {
        serde_json::from_value(json!({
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

    /// basic.json 을 JSON 으로 고친 뒤 검사한다. 요소 2 = 텍스트(title), 요소 0 = 이미지.
    fn errors(edit: impl FnOnce(&mut Value)) -> Vec<Invalid> {
        let mut json: Value = serde_json::from_str(BASIC).unwrap();
        edit(&mut json);
        validate_design(&serde_json::from_value(json).unwrap(), &preset())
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

    #[test]
    fn basic_fixture_is_valid() {
        assert_eq!(errors(|_| {}), vec![]);
    }

    #[test]
    fn position_and_size_boundaries() {
        for (v, ok) in [
            (-16385, false),
            (-16384, true),
            (32768, true),
            (32769, false),
        ] {
            assert_eq!(
                errors(|j| j["elements"][2]["x"] = v.into()),
                range("elements.x", ok)
            );
            assert_eq!(
                errors(|j| j["elements"][5]["y"] = v.into()),
                range("elements.y", ok)
            );
        }
        for (v, ok) in [(0, false), (1, true), (32768, true), (32769, false)] {
            assert_eq!(
                errors(|j| j["elements"][2]["w"] = v.into()),
                range("elements.w", ok)
            );
            assert_eq!(
                errors(|j| j["elements"][0]["h"] = v.into()),
                range("elements.h", ok)
            );
        }
    }

    #[test]
    fn rotation_is_zero_to_below_360() {
        for (v, ok) in [(-0.01, false), (0.0, true), (359.99, true), (360.0, false)] {
            let got = errors(|j| j["elements"][3]["rotation"] = v.into());
            assert_eq!(got, range("elements.rotation", ok), "{v}");
        }
    }

    #[test]
    fn text_size_and_length_boundaries() {
        for (v, ok) in [(0, false), (1, true), (2000, true), (2001, false)] {
            let got = errors(|j| j["elements"][2]["size"] = v.into());
            assert_eq!(got, range("elements.size", ok), "{v}");
        }
        for (n, ok) in [(0, true), (500, true), (501, false)] {
            let got = errors(|j| j["elements"][2]["text"] = "가".repeat(n).into());
            assert_eq!(got, range("elements.text", ok), "{n}");
        }
    }

    #[test]
    fn line_height_boundaries() {
        for (v, ok) in [(0.79, false), (0.8, true), (3.0, true), (3.01, false)] {
            let got = errors(|j| j["elements"][2]["lineHeight"] = v.into());
            assert_eq!(got, range("elements.lineHeight", ok), "{v}");
        }
    }

    #[test]
    fn element_count_limit() {
        let fill = |n: usize| {
            move |j: &mut Value| {
                let one = j["elements"][2].clone();
                j["elements"] = (0..n)
                    .map(|i| {
                        let mut e = one.clone();
                        e["id"] = format!("{i:08x}").into();
                        e
                    })
                    .collect();
            }
        };
        assert_eq!(errors(fill(500)), vec![]);
        assert_eq!(errors(fill(501)), only("elements", InvalidKind::TooMany));
    }

    #[test]
    fn duplicate_element_id() {
        let got = errors(|j| j["elements"][5]["id"] = "a1b2c3d4".into());
        assert_eq!(got, only("elements.id", InvalidKind::DupName));
    }

    #[test]
    fn element_id_must_be_8_lowercase_hex() {
        for bad in ["a1b2c3d", "a1b2c3d45", "A1B2C3D4", "g1b2c3d4", ""] {
            let got = errors(|j| j["elements"][5]["id"] = bad.into());
            assert_eq!(got, only("elements.id", InvalidKind::Format), "{bad}");
        }
    }

    #[test]
    fn colors_must_be_hex() {
        for (field, at) in [
            ("canvas.background", "/canvas/background"),
            ("elements.color", "/elements/2/color"),
            ("elements.fill", "/elements/4/fill"),
            ("elements.stroke.color", "/elements/5/stroke/color"),
        ] {
            let set = |c: &str| errors(|j| *j.pointer_mut(at).unwrap() = c.into());
            for bad in ["#12345", "#1234567", "112233", "#GGGGGG", "red"] {
                assert_eq!(set(bad), only(field, InvalidKind::Format), "{field} {bad}");
            }
            assert_eq!(set("#abcdef"), vec![], "{field}");
        }
    }

    #[test]
    fn path_d_length_limit() {
        for (n, ok) in [(10000, true), (10001, false)] {
            let got = errors(|j| j["elements"][7]["d"] = "M".repeat(n).into());
            assert_eq!(got, range("elements.d", ok), "{n}");
        }
    }

    #[test]
    fn path_d_allows_only_path_characters() {
        let set = |d: &str| errors(|j| j["elements"][7]["d"] = d.into());
        for ok in ["MmLlHhVvCcSsQqTtAaZz", "M0,0\tL-1.5e+3\r\n+2E-1 Z", ""] {
            assert_eq!(set(ok), vec![], "{ok:?}");
        }
        for bad in [
            "M0 0\"/><script>",
            "M0 0 B1 1",
            "url(#a)",
            "M0;0",
            "M0\u{a0}0",
            "M0\u{c}0",
            "M0\u{0}0",
            "M٠ 0",
        ] {
            let want = only("elements.d", InvalidKind::Format);
            assert_eq!(set(bad), want, "{bad:?}");
        }
    }

    #[test]
    fn image_src_must_be_asset_key_or_null() {
        for bad in ["../x.png", "", "x.png"] {
            let got = errors(|j| j["elements"][0]["src"] = bad.into());
            assert_eq!(got, only("elements.src", InvalidKind::Format), "{bad}");
        }
        assert_eq!(errors(|j| j["elements"][0]["src"] = Value::Null), vec![]);
    }

    /// 설명은 코드 포인트로 센다: 이모지(UTF-16 2칸)·한글 모두 300자 통과, 301자 E_RANGE.
    #[test]
    fn image_note_length_counts_code_points() {
        for ch in ["가", "😀", "a"] {
            for (n, ok) in [(0, true), (300, true), (301, false)] {
                let got = errors(|j| j["elements"][0]["aiNote"] = ch.repeat(n).into());
                assert_eq!(got, range("elements.aiNote", ok), "{ch} {n}");
            }
        }
    }

    #[test]
    fn image_note_fixture_is_valid() {
        let json = include_str!("../../../../shared/fixtures/design/v1/image-note.json");
        let d: Design = serde_json::from_str(json).unwrap();
        let note = d.elements.iter().find_map(|e| match &e.kind {
            ElementKind::Image(i) => i.ai_note.as_deref(),
            _ => None,
        });
        assert_eq!(note, Some("빨간 운동화 정면, 흰 배경"));
        assert_eq!(validate_design(&d, &preset()), vec![]);
    }

    #[test]
    fn canvas_must_equal_preset_size() {
        assert_eq!(
            errors(|j| j["canvas"]["w"] = 1081.into()),
            range("canvas.w", false)
        );
        assert_eq!(
            errors(|j| j["canvas"]["h"] = 1080.into()),
            range("canvas.h", false)
        );
    }
}
