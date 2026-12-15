// 기본 스킬 시험(builtin.rs 의 `mod tests`): T15.11 4종·처음 상태·두 언어 문구 키, 본문 크기, 칸 검사.
use popeditor_core::limits;

use super::*;
use crate::error::{AppError, ErrorCode};
use crate::skills::frontmatter::{When, Where};

/// 기본 스킬 본문 크기 목표(발주 기준 1~4KB) — 스킬 본문 상한보다 훨씬 작다.
const BODY_MAX_BYTES: usize = 4096;

fn catalog(src: &str) -> serde_json::Map<String, serde_json::Value> {
    serde_json::from_str(src).expect("message catalog is a JSON object")
}

#[test]
fn t15_11_four_builtins_in_fixed_order() {
    let names: Vec<_> = all().iter().map(|b| b.name).collect();
    assert_eq!(names, BUILTIN_NAMES);
}

#[test]
fn t15_11_initial_state_is_on_manual_both() {
    for b in all() {
        let meta = read(&b.front).expect(b.name);
        assert_eq!(meta.name, b.name);
        assert_eq!(meta.when, When::Manual, "{}", b.name);
        assert_eq!(meta.place, Where::Both, "{}", b.name);
        assert!(meta.enabled, "{}", b.name);
        // 기본값과 같아도 파일에 적어 둔다(내보낸 파일이 다른 도구에서도 같은 뜻이게).
        for line in [
            "popeditor-when: \"manual\"",
            "popeditor-where: \"generate,edit\"",
        ] {
            assert!(b.front.contains(line), "{} {line}", b.name);
        }
    }
}

#[test]
fn shipped_builtins_pass_field_check_but_stay_reserved() {
    for b in all() {
        let meta = read(&b.front).expect(b.name);
        assert_eq!(rules::check_fields(&meta, b.body), Ok(()), "{}", b.name);
        assert_eq!(
            rules::check(&meta, b.body),
            Err(AppError::new(ErrorCode::DupName, &[])),
            "{}",
            b.name
        );
    }
}

#[test]
fn description_is_one_english_line() {
    for b in all() {
        let d = read(&b.front).expect(b.name).description;
        assert!(!d.is_empty() && d.is_ascii(), "{}", b.name);
        assert!(!d.contains('\n'), "{}", b.name);
    }
}

#[test]
fn body_size_within_target_and_limit() {
    let max = limits::get().skill_body_max_bytes.min(BODY_MAX_BYTES);
    for b in all() {
        let n = b.body.len();
        assert!((1..=max).contains(&n), "{} {n}", b.name);
    }
}

#[test]
fn t15_11_title_and_desc_keys_in_both_catalogs() {
    let ko = catalog(include_str!("../../../shared/messages.ko.json"));
    let en = catalog(include_str!("../../../shared/messages.en.json"));
    for b in all() {
        let stem = b.name.to_uppercase().replace('-', "_");
        assert_eq!(b.title_key, format!("L_SKILL_BUILTIN_{stem}_TITLE"));
        assert_eq!(b.desc_key, format!("L_SKILL_BUILTIN_{stem}_DESC"));
        for key in [b.title_key, b.desc_key] {
            assert!(ko.contains_key(key) && en.contains_key(key), "{key}");
        }
    }
}

#[test]
fn get_finds_by_name_ignoring_case() {
    assert_eq!(get("sale-copy").map(|b| b.name), Some("sale-copy"));
    assert_eq!(get("Event-Notice").map(|b| b.name), Some("event-notice"));
    assert!(get("brand-tone").is_none());
}
