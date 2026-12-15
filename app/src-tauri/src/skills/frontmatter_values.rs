// skills::frontmatter 의 값 꼴(s56-structure §2-1·§2-2): 값 한 개 읽기와 새 값 쓰기.
// 읽는 꼴: 한 줄 평문·`'…'`·`"…"`(JSON 이스케이프)·블록 `|`·`>`(`-`·`+`)·들여쓴 이어지는 평문 줄.

use super::lines::{indent_of, key_value, tidy};
use super::{FrontError, Where};

pub(super) const QUOTE: FrontError = FrontError::Broken("bad quoted value");
pub(super) const HEADER: FrontError = FrontError::Broken("block header");

/// 평문 값 뒤 ` #…` 주석을 뗀다. 값 전체가 주석이면 빈 글.
pub(super) fn strip_comment(value: &str) -> &str {
    let value = value.trim_matches(' ');
    if value.starts_with('#') {
        return "";
    }
    value
        .split_once(" #")
        .map_or(value, |(v, _)| v)
        .trim_end_matches(' ')
}

/// 값 한 개를 글로 읽는다. 흐름 꼴·여러 줄 따옴표·아래로 중첩된 키나 목록은 깨짐.
/// 빈 값 아래 줄이 따옴표·흐름·블록 머리로 시작하면 YAML 은 그 꼴로 읽어 평문 이어짐과 값이 갈리므로 깨짐.
pub(super) fn scalar(value: &str, more: &[&str]) -> Result<String, FrontError> {
    let next = more
        .iter()
        .map(|l| tidy(l))
        .find(|t| !t.is_empty() && !t.starts_with('#'));
    let nested = |t: &str| {
        key_value(t).is_some()
            || t == "-"
            || t.starts_with("- ")
            || t.starts_with(['"', '\'', '[', '{', '|', '>'])
    };
    match value.chars().next() {
        Some(q @ ('"' | '\'')) => match quoted(value, q) {
            Some((text, rest)) if strip_comment(rest).is_empty() && next.is_none() => Ok(text),
            _ => Err(QUOTE),
        },
        Some('|' | '>') => block(value, more),
        Some('{' | '[') => Err(FrontError::Broken("flow value")),
        _ if strip_comment(value).is_empty() && next.is_some_and(nested) => {
            Err(FrontError::Broken("nested value"))
        }
        _ => {
            let rest = more.iter().map(|l| tidy(l)).filter(|t| !t.starts_with('#'));
            let rows: Vec<&str> = std::iter::once(value)
                .chain(rest)
                .map(strip_comment)
                .skip_while(|t| t.is_empty())
                .collect();
            Ok(fold(&rows))
        }
    }
}

/// 한 줄 따옴표 값과 닫는 따옴표 뒤 나머지. 큰따옴표는 JSON 이스케이프만 받는다.
pub(super) fn quoted(value: &str, q: char) -> Option<(String, &str)> {
    let mut out = String::new();
    let mut chars = value.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        if c == q {
            let rest = value.get(i + 1..)?;
            if q == '\'' && rest.starts_with('\'') {
                chars.next();
                out.push(c);
                continue;
            }
            return Some((out, rest));
        }
        if c != '\\' || q == '\'' {
            out.push(c);
            continue;
        }
        let (_, e) = chars.next()?;
        out.push(match e {
            '"' | '\\' | '/' => e,
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => {
                let hex: String = chars.by_ref().take(4).map(|(_, h)| h).collect();
                // from_str_radix 는 앞 `+` 를 받아서 먼저 16진 숫자 4개인지 본다.
                if hex.len() != 4 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
            }
            _ => return None,
        });
    }
    None
}

/// 블록 값: `|` 는 줄 그대로, `>` 는 접기. `-` 는 끝 줄바꿈을 떼고, 없거나 `+` 면 하나 남긴다.
// shortcut: `+` 도 블록 뒤 빈 줄을 세지 않아 기본과 같게 읽는다, 앞머리 값의 끝 빈 줄이 뜻을 가질 때 다시 본다.
fn block(header: &str, more: &[&str]) -> Result<String, FrontError> {
    let mut chars = header.chars();
    let literal = chars.next() == Some('|');
    let rest = chars.as_str();
    let (strip, rest) = match rest.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, rest.strip_prefix('+').unwrap_or(rest)),
    };
    if !strip_comment(rest).is_empty() {
        return Err(HEADER);
    }
    let Some(base) = more
        .iter()
        .find(|l| !tidy(l).is_empty())
        .map(|l| indent_of(l))
    else {
        return Ok(String::new());
    };
    let rows = more
        .iter()
        .map(|l| match l.trim_end_matches('\n') {
            l if tidy(l).is_empty() => Some(""),
            l => l.get(base..).filter(|_| indent_of(l) >= base),
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(FrontError::Broken("block indent"))?;
    let mut text = if literal {
        rows.join("\n")
    } else {
        fold(&rows)
    };
    if !strip && !text.is_empty() {
        text.push('\n');
    }
    Ok(text)
}

/// 접기: 이어진 줄은 공백 하나로, 빈 줄은 줄바꿈으로, 더 들여쓴 줄 앞뒤는 줄바꿈 그대로.
fn fold(rows: &[&str]) -> String {
    let mut out = String::new();
    let (mut breaks, mut prev_more, mut started) = (0, false, false);
    for row in rows {
        if tidy(row).is_empty() {
            breaks += 1;
            continue;
        }
        let more = row.starts_with([' ', '\t']);
        if started && (prev_more || more) {
            breaks += 1;
        } else if started && breaks == 0 {
            out.push(' ');
        }
        out.extend(std::iter::repeat_n('\n', breaks));
        out.push_str(row);
        (breaks, prev_more, started) = (0, more, true);
    }
    out
}

/// 쉼표 구분, 공백·순서·겹침 무시. 목록 밖 조각이 하나라도 있으면 None.
pub(super) fn parse_where(value: &str) -> Option<Where> {
    let (mut generate, mut edit) = (false, false);
    for part in value.split(',') {
        match part.trim() {
            "generate" => generate = true,
            "edit" => edit = true,
            _ => return None,
        }
    }
    Some(match (generate, edit) {
        (true, true) => Where::Both,
        (true, false) => Where::Generate,
        (false, _) => Where::Edit,
    })
}

/// YAML 큰따옴표 값(JSON 이스케이프와 같은 꼴). 제어 문자·줄 구분자(U+0085·U+2028·U+2029)·
/// U+FEFF·U+FFFE·U+FFFF 는 `\uXXXX`(앞머리에 날것으로 두면 깨짐 판정·해석기 차이를 부른다).
pub(super) fn quote(value: &str) -> String {
    let mut out = String::from('"');
    for c in value.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control()
                || matches!(
                    c,
                    '\u{85}' | '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}'
                ) =>
            {
                out.push_str(&format!("\\u{:04x}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
