//! 파일명 규칙 — spec F3·F9. 토큰 `{project}` `{preset}` `{date}` `{n}` 치환과 금지 문자 검사.

use crate::validate::{limits, InvalidKind};

/// Windows 파일명 금지 문자(F3).
const FORBIDDEN: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// Windows 예약 이름(COM·LPT + 숫자는 [`is_reserved`] 가 따로 본다).
const RESERVED: &[&str] = &["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

/// 금지 문자·제어 문자·방향 제어/마크(U+061C, U+200E·200F, U+202A~202E, U+2066~2069)·
/// 폭 없는 문자(U+200B~200D, U+FEFF)·줄 구분(U+2028·2029).
fn is_bad_char(c: char) -> bool {
    FORBIDDEN.contains(&c)
        || c.is_control()
        || matches!(
            c,
            '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

/// 첫 `.` 앞 부분(끝 공백·점 제거)이 예약 이름이면 true(대소문자 무시).
/// COM·LPT 는 뒤 한 글자가 1~9 또는 위첨자 ¹²³ 일 때.
fn is_reserved(s: &str) -> bool {
    let stem = s.split_once('.').map_or(s, |(stem, _)| stem);
    let stem = stem.trim_end_matches([' ', '.']).to_ascii_uppercase();
    RESERVED.contains(&stem.as_str())
        || stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|rest| {
                let mut cs = rest.chars();
                matches!(
                    (cs.next(), cs.next()),
                    (Some('1'..='9' | '¹' | '²' | '³'), None)
                )
            })
}

/// 이름이 파일명에 그대로 들어가도 안전하면 true(F3): 나쁜 글자·예약 이름·끝 점/공백 없음. 빈 문자열은 true.
pub(crate) fn is_safe_name(s: &str) -> bool {
    !s.contains(is_bad_char) && !is_reserved(s) && !s.ends_with(['.', ' '])
}

/// 토큰 값. 시계는 읽지 않는다 — 날짜는 호출자가 넘긴다.
pub struct FileNameCtx<'a> {
    pub project: &'a str,
    pub preset: &'a str,
    /// `YYYYMMDD`
    pub date: &'a str,
    /// 이름 충돌 번호(F9: 같은 이름이 있으면 올림), 1부터, 0 채움 없음.
    pub n: u32,
}

/// 치환 값에서만 더 바꾸는 서식·보이지 않는 글자: 소프트 하이픈·결합 가리개·몽골어 모음 구분·
/// U+2060~206F·변이 선택자 U+FE00~FE0F·태그 U+E0000~E007F·한글 채움(U+115F·1160·3164·FFA0).
/// 규칙 글자·이름 검사([`is_safe_name`])는 넓히지 않는다 — 저장된 프리셋·프로젝트가 거부되지 않게.
fn is_bad_value_char(c: char) -> bool {
    is_bad_char(c)
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{115F}'
                | '\u{1160}'
                | '\u{180E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FFA0}'
                | '\u{E0000}'..='\u{E007F}'
        )
}

/// 치환 값의 나쁜 글자([`is_bad_value_char`])를 `_` 로 바꿔 붙인다(F9).
fn push_value(out: &mut String, value: &str) {
    out.extend(
        value
            .chars()
            .map(|c| if is_bad_value_char(c) { '_' } else { c }),
    );
}

/// 글자 수가 `fileNameMaxChars` 를 넘으면 `NameTooLong`(F9 E_NAME_TOO_LONG, OS 무관).
pub(crate) fn check_len(name: &str) -> Result<(), InvalidKind> {
    if name.chars().count() > limits().file_name_max_chars {
        return Err(InvalidKind::NameTooLong);
    }
    Ok(())
}

/// 맨 앞 점과 끝 점·공백은 `_` 로, 예약 이름이면 첫 `.` 앞(없으면 끝)에 `_` 를 넣는다.
fn make_safe(mut s: String) -> String {
    if s.starts_with('.') {
        s.replace_range(..1, "_");
    }
    let keep = s.trim_end_matches(['.', ' ']).len();
    let tail = s.len() - keep;
    s.truncate(keep);
    s.extend(std::iter::repeat_n('_', tail));
    if is_reserved(&s) {
        s.insert(s.find('.').unwrap_or(s.len()), '_');
    }
    s
}

/// 토큰 치환. 규칙 글자에 나쁜 글자가 있으면 `Filename`, 치환 값의 나쁜 글자는 `_`.
fn substitute(rule: &str, ctx: &FileNameCtx) -> Result<String, InvalidKind> {
    let mut out = String::new();
    let mut rest = rule;
    let literal = |out: &mut String, s: &str| {
        if s.contains(is_bad_char) {
            return Err(InvalidKind::Filename);
        }
        out.push_str(s);
        Ok(())
    };
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else {
            break;
        };
        literal(&mut out, &rest[..open])?;
        match &rest[open + 1..open + len] {
            "project" => push_value(&mut out, ctx.project),
            "preset" => push_value(&mut out, ctx.preset),
            "date" => push_value(&mut out, ctx.date),
            "n" => out.push_str(&ctx.n.to_string()),
            name => {
                return Err(InvalidKind::Token {
                    name: name.to_string(),
                })
            }
        }
        rest = &rest[open + len + 1..];
    }
    literal(&mut out, rest)?;
    Ok(out)
}

/// 규칙의 토큰을 치환한 파일 이름(확장자 제외 — 호출자가 `.<형식>` 을 붙인다).
/// 닫는 `}` 가 없는 `{` 는 글자 그대로 둔다.
/// 계약(storage `write_new` 가 기댐): `Ok` 이름은 OS 무관하게 [`is_safe_name`] 이고 점으로 시작하지 않는다 —
/// 치환 값의 나쁜 글자([`is_bad_value_char`])는 `_`, 맨 앞 점·끝 점·공백은 `_`, Windows 예약 이름은 첫 `.` 앞에 `_`.
/// 알 수 없는 토큰 → `Token`. 규칙 글자의 나쁜 글자·빈 결과 → `Filename`. `fileNameMaxChars` 초과 → `NameTooLong`.
pub fn render(rule: &str, ctx: &FileNameCtx) -> Result<String, InvalidKind> {
    let out = make_safe(substitute(rule, ctx)?);
    if out.is_empty() {
        return Err(InvalidKind::Filename);
    }
    check_len(&out)?;
    Ok(out)
}

/// 규칙 글자만 검사한다(F3 저장). 예약 이름·끝 점/공백도 고치지 않고 거부한다.
/// 토큰 값은 짧은 자리표시라 `{project}` 단독 규칙도 통과한다.
pub(crate) fn check_rule(rule: &str) -> Result<(), InvalidKind> {
    let placeholder = FileNameCtx {
        project: "p",
        preset: "p",
        date: "00000000",
        n: 1,
    };
    let out = substitute(rule, &placeholder)?;
    if out.is_empty() || !is_safe_name(&out) {
        return Err(InvalidKind::Filename);
    }
    check_len(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> FileNameCtx<'static> {
        FileNameCtx {
            project: "봄세일",
            preset: "본관 1F 세로",
            date: "20261204",
            n: 1,
        }
    }

    #[test]
    fn t3_4_default_rule_matches_spec_example() {
        assert_eq!(
            render("{project}_{preset}_{n}", &ctx()).unwrap(),
            "봄세일_본관 1F 세로_1"
        );
        assert_eq!(render("{date}-{n}{", &ctx()).unwrap(), "20261204-1{");
    }

    #[test]
    fn t3_4_unknown_token_is_rejected() {
        for (rule, name) in [("{project}_{size}", "size"), ("{}", ""), ("{{n}", "{n")] {
            assert_eq!(
                render(rule, &ctx()),
                Err(InvalidKind::Token {
                    name: name.to_string()
                }),
                "{rule}"
            );
            assert!(check_rule(rule).is_err(), "{rule}");
        }
    }

    #[test]
    fn t3_4_forbidden_chars_are_rejected() {
        for c in FORBIDDEN {
            let rule = format!("{{project}}{c}{{n}}");
            assert_eq!(render(&rule, &ctx()), Err(InvalidKind::Filename), "{c}");
            assert_eq!(check_rule(&rule), Err(InvalidKind::Filename), "{c}");
        }
        assert_eq!(check_rule("{project}_{preset}_{date}_{n}"), Ok(()));
    }

    #[test]
    fn t9_forbidden_chars_in_values_become_underscore() {
        let ctx = FileNameCtx {
            project: "../a:b\u{202E}",
            preset: "x*y?",
            date: "2026|12",
            n: 1,
        };
        assert_eq!(
            render("{project}-{preset}-{date}", &ctx).unwrap(),
            "_._a_b_-x_y_-2026_12"
        );
        assert_eq!(render("{project}:", &ctx), Err(InvalidKind::Filename));
    }

    #[test]
    fn t9_rendered_name_is_always_safe() {
        for (rule, project, want) in [
            ("{project}", "a:b", "a_b"),
            ("{project}", "a\nb\u{7F}", "a_b_"),
            ("{project}", "a. .", "a___"),
            ("{project}", "..", "__"),
            ("{project}", ".hidden", "_hidden"),
            (".{n}", "p", "_1"),
            (
                "{project}",
                "a\u{00AD}b\u{2060}c\u{FE0F}\u{E0041}\u{3164}\u{115F}\u{FFA0}",
                "a_b_c_____",
            ),
            ("{project}", "CON", "CON_"),
            ("{project}", "con.x", "con_.x"),
            ("{project}", "CON .x", "CON _.x"),
            ("{project}", "nul.", "nul_"),
            ("{project}{n}", "LPT", "LPT1_"),
            ("{project}", "COM¹", "COM¹_"),
        ] {
            let ctx = FileNameCtx { project, ..ctx() };
            let got = render(rule, &ctx).unwrap();
            assert_eq!(got, want, "{project:?}");
            assert!(is_safe_name(&got) && !got.starts_with('.'), "{got:?}");
        }
        for rule in ["CON", "{n}.", "{n} "] {
            assert_eq!(check_rule(rule), Err(InvalidKind::Filename), "{rule:?}");
        }
    }

    #[test]
    fn t9_value_only_chars_do_not_narrow_rule_or_name_checks() {
        for s in ["a\u{00AD}{n}", "\u{3164}{n}", ".{n}", "a\u{FE0F}{n}"] {
            assert_eq!(check_rule(s), Ok(()), "{s:?}");
            assert!(is_safe_name(s), "{s:?}");
        }
    }

    #[test]
    fn t3_4_file_safe_name_rejects_unsafe_names() {
        use crate::{validate_file_safe_name, Invalid};
        let bad = [
            "CON",
            "con.x",
            "COM1",
            "lpt9.tar",
            "a\nb",
            "a\u{202E}b",
            "a\u{2069}",
            "a.",
            "a ",
            "a:b",
        ];
        for name in bad {
            let expected = vec![Invalid {
                field: "name",
                kind: InvalidKind::Filename,
            }];
            assert_eq!(validate_file_safe_name("name", name), expected, "{name:?}");
        }
        for name in ["", "CONSOLE", "COM0", "본관 1F 세로", "a.b"] {
            assert_eq!(validate_file_safe_name("name", name), vec![], "{name:?}");
        }
    }

    #[test]
    fn t3_4_control_and_bidi_chars_are_rejected() {
        for rule in ["a\nb{n}", "a\u{202E}{n}", "{n}\u{2066}x", "a\u{7F}"] {
            assert_eq!(check_rule(rule), Err(InvalidKind::Filename), "{rule:?}");
        }
    }

    #[test]
    fn t3_4_empty_or_too_long_result_is_rejected() {
        let empty = FileNameCtx {
            project: "",
            ..ctx()
        };
        assert_eq!(render("{project}", &empty), Err(InvalidKind::Filename));
        assert_eq!(check_rule("{project}"), Ok(()));
        let long = "가".repeat(limits().file_name_max_chars);
        let full = FileNameCtx {
            project: &long,
            ..ctx()
        };
        assert_eq!(render("{project}", &full).unwrap(), long);
        assert_eq!(render("{project}_", &full), Err(InvalidKind::NameTooLong));
    }

    #[test]
    fn t3_4_reserved_or_trailing_result_is_rejected() {
        for rule in [
            "CON",
            "con.x",
            "COM{n}",
            "Lpt9",
            "nul.tar.gz",
            "{n}.",
            "{n} ",
        ] {
            assert_eq!(check_rule(rule), Err(InvalidKind::Filename), "{rule:?}");
        }
        for rule in ["CONSOLE", "COM0", "COM10", "x.CON", "{n}.x"] {
            assert_eq!(check_rule(rule), Ok(()), "{rule:?}");
        }
    }

    #[test]
    fn t3_4_reserved_variants_and_invisible_chars_are_rejected() {
        for name in [
            "CON .txt",
            "nul .x",
            "COM¹",
            "lpt³.png",
            "CONIN$",
            "conout$.log",
            "a\u{200E}b",
            "a\u{200B}",
            "\u{FEFF}a",
            "a\u{2028}b",
            "a\u{061C}",
        ] {
            assert!(!is_safe_name(name), "{name:?}");
        }
        for name in ["COM10", "CONSOLE", "com"] {
            assert!(is_safe_name(name), "{name:?}");
        }
    }
}
