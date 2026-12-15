// skills::commands::input: 저장 폼 값의 IPC 경계 검사(F15 무결성, s56-structure §2-3) — 바이트·개수를 먼저 보고
// 쓰는 때·쓰는 곳 글자를 타입으로 바꾼다. 오류는 rules 와 같은 코드·칸 이름이고 사용자 값은 싣지 않는다.
use popeditor_core::limits;

use super::SkillInput;
use crate::error::{AppError, ErrorCode};
use crate::skills::frontmatter::{Meta, When, Where};

/// UTF-8 한 글자의 최대 바이트 — 글자 수 상한을 세기 전에 바이트로 먼저 거른다.
const MAX_CHAR_BYTES: usize = 4;

/// 폼 값 → Meta(켜기는 켬, 부르는 쪽이 편집이면 바꿈). 값은 고치지 않는다 — 앞뒤 줄바꿈도 rules 가 제어 문자로 거부.
pub(super) fn to_meta(input: &SkillInput) -> Result<Meta, AppError> {
    name_arg(&input.name)?;
    let l = limits::get();
    let (title, desc) = (l.skill_title_max_chars, l.skill_description_max_chars);
    let body = l.skill_body_max_bytes;
    let caps = [
        ("title", &input.title, title * MAX_CHAR_BYTES, 1, title),
        (
            "description",
            &input.description,
            desc * MAX_CHAR_BYTES,
            0,
            desc,
        ),
        ("body", &input.body, body, 1, body),
    ];
    for (field, text, max_bytes, min, max) in caps {
        if text.len() > max_bytes {
            return Err(range_error(field, min, max));
        }
    }
    Ok(Meta {
        name: input.name.clone(),
        description: input.description.clone(),
        title: input.title.clone(),
        when: when(&input.when)?,
        place: place(&input.place)?,
        enabled: true,
    })
}

/// 이름 인자는 글자 규칙을 보기 전에 길이부터(이름은 ASCII 라 바이트 = 글자).
pub(super) fn name_arg(name: &str) -> Result<(), AppError> {
    if name.len() <= limits::get().skill_name_max_chars {
        return Ok(());
    }
    Err(format_error("name", "L_SKILL_NAME_EXAMPLE"))
}

fn when(value: &str) -> Result<When, AppError> {
    match value {
        "auto" => Ok(When::Auto),
        "manual" => Ok(When::Manual),
        _ => Err(format_error("when", "manual")),
    }
}

/// 쓰는 곳 1~2개(E_RANGE), 값은 `generate`·`edit` 를 한 번씩만(E_FORMAT).
fn place(items: &[String]) -> Result<Where, AppError> {
    if !(1..=2).contains(&items.len()) {
        return Err(range_error("where", 1, 2));
    }
    let items: Vec<&str> = items.iter().map(String::as_str).collect();
    match items.as_slice() {
        ["generate"] => Ok(Where::Generate),
        ["edit"] => Ok(Where::Edit),
        ["generate", "edit"] | ["edit", "generate"] => Ok(Where::Both),
        _ => Err(format_error("where", "generate")),
    }
}

pub(super) fn range_error(field: &str, min: usize, max: usize) -> AppError {
    let (min, max) = (min.to_string(), max.to_string());
    let params = [
        ("field", field),
        ("min", min.as_str()),
        ("max", max.as_str()),
    ];
    AppError::new(ErrorCode::Range, &params)
}

pub(super) fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}
