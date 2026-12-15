// 칸 검사·고쳐 받기 시험(rules.rs 의 `mod tests`): T15.13 경계값 안팎·예약 이름·제어 문자, T15.14 이름·제목·설명 고쳐 받기.
use super::*;
use crate::skills::frontmatter::Where;

const EXAMPLE: &str = "L_SKILL_NAME_EXAMPLE";
const RESERVED: &str = "L_SKILL_NAME_RESERVED";

fn meta(name: &str) -> Meta {
    Meta {
        name: name.to_owned(),
        description: "Keeps the brand voice.".to_owned(),
        title: "Brand tone".to_owned(),
        when: When::Manual,
        place: Where::Both,
        enabled: true,
    }
}

fn format_name(example: &str) -> AppError {
    let params = [("field", "name"), ("example", example)];
    AppError::new(ErrorCode::Format, &params)
}

fn range(field: &str, min: usize, max: usize) -> AppError {
    let (min, max) = (min.to_string(), max.to_string());
    AppError::new(
        ErrorCode::Range,
        &[("field", field), ("min", &min), ("max", &max)],
    )
}

#[test]
fn limits_used_are_the_f15_values() {
    let l = limits::get();
    assert_eq!(l.skill_name_max_chars, 64);
    assert_eq!(l.skill_title_max_chars, 60);
    assert_eq!(l.skill_description_max_chars, 200);
    assert_eq!(l.skill_body_max_bytes, 65536);
}

#[test]
fn valid_names_pass() {
    for name in [
        "a",
        "0",
        "brand-tone",
        "a1-b2-c3",
        "com0",
        "com10",
        "lpt",
        "console",
        "conx",
    ] {
        assert_eq!(check(&meta(name), "body"), Ok(()), "{name}");
    }
    assert_eq!(check(&meta(&"a".repeat(64)), "body"), Ok(()));
}

#[test]
fn bad_and_device_names_are_format_errors_checked_first() {
    let long = "a".repeat(65);
    let shapes = [
        "", "Brand", "a--b", "-a", "a-", "-", "a_b", "a b", "a.b", "가", "é", &long,
    ];
    let devices = ["con", "nul", "aux", "prn", "com1", "com9", "lpt1", "lpt9"];
    for (names, example) in [(&shapes[..], EXAMPLE), (&devices[..], RESERVED)] {
        for name in names {
            let got = check(&meta(name), "body");
            assert_eq!(got, Err(format_name(example)), "{name:?}");
        }
    }
    let mut m = meta("Bad");
    m.title = String::new();
    assert_eq!(check(&m, ""), Err(format_name(EXAMPLE)));
}

#[test]
fn builtin_names_are_dup_name() {
    for name in ["copy-polish", "sale-copy", "event-notice", "english-polish"] {
        let err = check(&meta(name), "body").expect_err(name);
        assert_eq!(err, AppError::new(ErrorCode::DupName, &[]), "{name}");
    }
}

#[test]
fn title_counts_trimmed_chars_1_to_60() {
    let mut m = meta("brand-tone");
    for ok in [
        "t".repeat(60),
        "가".repeat(60),
        format!("  {}  ", "t".repeat(60)),
    ] {
        m.title = ok;
        assert_eq!(check(&m, "body"), Ok(()));
    }
    for bad in [
        String::new(),
        "   ".to_owned(),
        "t".repeat(61),
        "가".repeat(61),
    ] {
        m.title = bad;
        assert_eq!(check(&m, "body"), Err(range("title", 1, 60)));
    }
}

#[test]
fn description_counts_chars_0_to_200() {
    let mut m = meta("brand-tone");
    for ok in [String::new(), "d".repeat(200), "가".repeat(200)] {
        m.description = ok;
        assert_eq!(check(&m, "body"), Ok(()));
    }
    for bad in ["d".repeat(201), "가".repeat(201)] {
        m.description = bad;
        assert_eq!(check(&m, "body"), Err(range("description", 0, 200)));
    }
}

#[test]
fn body_counts_bytes_1_to_limit() {
    let m = meta("brand-tone");
    assert_eq!(check(&m, &"b".repeat(65536)), Ok(()));
    assert_eq!(check(&m, "b"), Ok(()));
    assert_eq!(check(&m, ""), Err(range("body", 1, 65536)));
    assert_eq!(check(&m, &"b".repeat(65537)), Err(range("body", 1, 65536)));
    // 3바이트 글자 21846개 = 65538바이트: 글자 수가 아니라 바이트로 센다.
    assert_eq!(check(&m, &"가".repeat(21846)), Err(range("body", 1, 65536)));
}

#[test]
fn errors_do_not_carry_user_values() {
    let mut m = meta("brand-tone");
    m.title = "secret-title".repeat(10);
    let err = check(&m, "body").expect_err("title too long");
    assert!(!format!("{err:?}").contains("secret-title"));
    let err = check(&meta("Secret-Name"), "body").expect_err("bad name");
    assert!(!format!("{err:?}").contains("Secret-Name"));
}

#[test]
fn valid_import_is_not_fixed() {
    let m = meta("brand-tone");
    assert_eq!(fix_on_import(m.clone()), (m, false));
}

#[test]
fn import_name_is_lowercased_and_dashed() {
    for (raw, want) in [
        ("Brand_Voice", "brand-voice"),
        ("--A__b--", "a-b"),
        ("My  Cool.Skill!", "my-cool-skill"),
        ("a--b", "a-b"),
        ("가나다-tone", "tone"),
        ("v2 Draft", "v2-draft"),
    ] {
        let (m, fixed) = fix_on_import(meta(raw));
        assert_eq!((m.name.as_str(), fixed), (want, true), "{raw:?}");
    }
}

#[test]
fn import_name_empty_after_fix_becomes_skill() {
    for raw in ["", "---", "___", "가나다", "!!"] {
        let (m, fixed) = fix_on_import(meta(raw));
        assert_eq!((m.name.as_str(), fixed), ("skill", true), "{raw:?}");
    }
}

#[test]
fn import_name_is_cut_at_64_without_trailing_dash() {
    let (m, _) = fix_on_import(meta(&"a".repeat(70)));
    assert_eq!(m.name, "a".repeat(64));
    let raw = format!("{}_b", "a".repeat(63));
    let (m, fixed) = fix_on_import(meta(&raw));
    assert_eq!((m.name, fixed), ("a".repeat(63), true));
}

#[test]
fn import_title_follows_fixed_name_cut_at_60_only_when_it_was_the_name() {
    let (a61, a300) = ("a".repeat(61), "a".repeat(300));
    let cut = &a61[..60];
    for (name, want) in [("Brand_Voice", "brand-voice"), (&a61, cut), (&a300, cut)] {
        let mut raw = meta(name);
        raw.title = raw.name.clone();
        let (m, fixed) = fix_on_import(raw);
        assert_eq!((m.title.as_str(), fixed), (want, true), "{name}");
        assert_eq!(check(&m, "body"), Ok(()), "{name}");
    }
    assert_eq!(fix_on_import(meta("Brand_Voice")).0.title, "Brand tone");
}

#[test]
fn control_and_direction_chars_rejected_on_save_dropped_on_import() {
    let marks = ['\u{200E}', '\u{200F}', '\u{202A}', '\u{2066}', '\u{2069}'];
    let field_only = |f| {
        let params = [("field", f), ("example", "L_SKILL_TEXT_EXAMPLE")];
        Err(AppError::new(ErrorCode::Format, &params))
    };
    for c in ['\0', '\n', '\u{202E}'].into_iter().chain(marks) {
        let mut raw = meta("brand-voice");
        raw.description = format!("Keeps{c} voice");
        assert_eq!(check(&raw, "body"), field_only("description"), "{c:?}");
        raw.title = format!("Brand{c} tone");
        assert_eq!(check(&raw, "body"), field_only("title"), "{c:?}");
        let (m, fixed) = fix_on_import(raw.clone());
        let got = (m.title.as_str(), m.description.as_str(), fixed);
        assert_eq!(got, ("Brand tone", "Keeps voice", true), "{c:?}");
        assert_eq!(check(&m, "body"), Ok(()), "{c:?}");
        raw.title = format!("{c} {c}");
        assert_eq!(fix_on_import(raw).0.title, "brand-voice", "{c:?}");
    }
}

#[test]
fn import_description_is_cut_at_200_chars() {
    let mut raw = meta("brand-voice");
    raw.description = "d".repeat(350);
    let (m, fixed) = fix_on_import(raw);
    assert_eq!((m.description, fixed), ("d".repeat(200), true));
    let mut raw = meta("brand-voice");
    raw.description = "가".repeat(201);
    assert_eq!(fix_on_import(raw).0.description, "가".repeat(200));
    let mut raw = meta("brand-voice");
    raw.description = String::new();
    assert_eq!(fix_on_import(raw.clone()), (raw, false));
}

#[test]
fn import_auto_is_lowered_to_manual() {
    let mut raw = meta("brand-voice");
    raw.when = When::Auto;
    let (m, fixed) = fix_on_import(raw);
    assert_eq!((m.when, fixed), (When::Manual, true));
}

#[test]
fn import_keeps_place_and_enabled() {
    let mut raw = meta("Brand_Voice");
    raw.place = Where::Edit;
    raw.enabled = false;
    let (m, _) = fix_on_import(raw);
    assert_eq!((m.place, m.enabled), (Where::Edit, false));
}

#[test]
fn fixed_import_passes_check_except_reserved_names() {
    for raw in ["Brand_Voice", "--A__b--", "가나다", &"x".repeat(300)] {
        let (m, _) = fix_on_import(meta(raw));
        assert_eq!(check(&m, "body"), Ok(()), "{raw:?}");
    }
    let (m, _) = fix_on_import(meta("CON"));
    assert_eq!(check(&m, "body"), Err(format_name(RESERVED)));
    let (m, _) = fix_on_import(meta("Copy_Polish"));
    assert_eq!(m.name, "copy-polish");
    assert_eq!(
        check(&m, "body"),
        Err(AppError::new(ErrorCode::DupName, &[]))
    );
}
