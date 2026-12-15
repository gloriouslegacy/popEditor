// skills::rules: 스킬 칸 검사(저장 경계 — 폼 저장·직접 호출 공통)와 가져올 때 고쳐 받기(F15 무결성, s56-structure §2-3).
// 오류 params 는 칸 이름·숫자만 싣고 사용자 값은 싣지 않는다(F14 T14.5).

use popeditor_core::limits;

use crate::error::{AppError, ErrorCode};

use super::builtin::BUILTIN_NAMES;
use super::frontmatter::{Meta, When};

/// 폴더 이름으로 못 쓰는 Windows 장치 이름(`com1`~`com9`·`lpt1`~`lpt9` 는 `is_device` 가 본다).
const DEVICE_NAMES: [&str; 4] = ["con", "nul", "aux", "prn"];
/// 고친 이름이 비면 쓰는 이름(F15 '고쳐서 받기', 2026-12-15 사용자 확정).
const FALLBACK_NAME: &str = "skill";

/// 저장 전 칸 검사. 이름 → 제목 → 설명 → 본문 순으로 처음 어긋난 칸 하나를 돌려준다.
/// 쓰는 때·쓰는 곳은 `When`·`Where` 타입이 이미 보장한다(문자열 해석은 명령 인자 쪽).
pub(crate) fn check(meta: &Meta, body: &str) -> Result<(), AppError> {
    // 기본 이름은 이름 형식을 늘 지켜서, 먼저 봐도 '이름 → 제목 …' 순서가 같다.
    if BUILTIN_NAMES.contains(&meta.name.as_str()) {
        return Err(AppError::new(ErrorCode::DupName, &[]));
    }
    check_fields(meta, body)
}

/// `check` 에서 기본 이름 거부만 뺀 검사 — 기본 스킬 자신을 검사할 때(builtin).
pub(super) fn check_fields(meta: &Meta, body: &str) -> Result<(), AppError> {
    let reserved = is_device(&meta.name);
    if reserved || !valid_name(&meta.name) {
        let example = if reserved {
            "L_SKILL_NAME_RESERVED"
        } else {
            "L_SKILL_NAME_EXAMPLE"
        };
        let params = [("field", "name"), ("example", example)];
        return Err(AppError::new(ErrorCode::Format, &params));
    }
    let l = limits::get();
    plain("title", &meta.title)?;
    let title = meta.title.trim().chars().count();
    within("title", title, 1, l.skill_title_max_chars)?;
    plain("description", &meta.description)?;
    let description = meta.description.chars().count();
    within("description", description, 0, l.skill_description_max_chars)?;
    within("body", body.len(), 1, l.skill_body_max_bytes)
}

/// 가져온 스킬을 F15 '고쳐서 받기' 규칙으로 고친다. 둘째 값은 하나라도 고쳤는지(I_SKILL_FIXED 안내).
/// 장치 이름·기본 스킬 이름은 고칠 규칙이 없어 그대로 두고 `check` 가 거부한다.
pub(crate) fn fix_on_import(meta: Meta) -> (Meta, bool) {
    let l = limits::get();
    let name = fix_name(&meta.name);
    let title = meta.title.replace(banned, "");
    // 앞머리에 제목이 없으면 읽을 때 원래 이름이 들어 있다. 그때와 글자를 빼서 빈 제목은 고친 이름을 쓴다. 둘 다 제목 상한에서 자른다.
    let source = if meta.title == meta.name || title.trim().is_empty() {
        &name
    } else {
        &title
    };
    let fixed = Meta {
        title: source.chars().take(l.skill_title_max_chars).collect(),
        name,
        description: meta
            .description
            .replace(banned, "")
            .chars()
            .take(l.skill_description_max_chars)
            .collect(),
        // 남이 만든 글이 모르는 사이 모든 요청에 들어가지 않게 부를 때만으로 낮춘다(F15, Q2).
        when: When::Manual,
        ..meta.clone()
    };
    let changed = fixed != meta;
    (fixed, changed)
}

/// `^[a-z0-9]+(-[a-z0-9]+)*$`, 1~skillNameMaxChars 자(settings::skill_prefs 와 같은 규칙).
fn valid_name(name: &str) -> bool {
    let part_ok = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    name.len() <= limits::get().skill_name_max_chars && name.split('-').all(part_ok)
}

fn is_device(name: &str) -> bool {
    let numbered = name
        .strip_prefix("com")
        .or_else(|| name.strip_prefix("lpt"));
    DEVICE_NAMES.contains(&name)
        || matches!(numbered, Some(d) if d.len() == 1 && ("1"..="9").contains(&d))
}

/// 소문자로 → 허용 밖 글자는 `-` → 연속·앞 `-` 는 넣지 않음 → 길이에서 자름 → 끝 `-` 제거 → 비면 `skill`.
fn fix_name(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let cut: String = out
        .chars()
        .take(limits::get().skill_name_max_chars)
        .collect();
    match cut.trim_end_matches('-') {
        "" => FALLBACK_NAME.to_owned(),
        name => name.to_owned(),
    }
}

/// 제어 문자(줄바꿈·NUL 포함)와 글자 방향을 바꾸는 서식 문자(F15 무결성).
fn banned(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn plain(field: &str, text: &str) -> Result<(), AppError> {
    if text.contains(banned) {
        let params = [("field", field), ("example", "L_SKILL_TEXT_EXAMPLE")];
        return Err(AppError::new(ErrorCode::Format, &params));
    }
    Ok(())
}

fn within(field: &str, n: usize, min: usize, max: usize) -> Result<(), AppError> {
    if (min..=max).contains(&n) {
        return Ok(());
    }
    let (min, max) = (min.to_string(), max.to_string());
    let params = [
        ("field", field),
        ("min", min.as_str()),
        ("max", max.as_str()),
    ];
    Err(AppError::new(ErrorCode::Range, &params))
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
