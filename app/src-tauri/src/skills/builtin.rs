// skills::builtin: 앱에 박힌 기본 스킬 4종(F15). 본문은 `resources/skills/<이름>.md`, 화면 제목·설명은 문구 키.
// 처음 상태(켬·부를 때만·생성과 수정 둘 다)는 각 파일 앞머리에 있다. 고칠 수 없고 복제만 된다.
use std::sync::LazyLock;

use super::frontmatter::{read, split};
use super::rules;

/// 기본 스킬 이름(이 순서가 요청에 넣는 순서, F15). 내 스킬 이름으로 쓰면 E_DUP_NAME.
pub(crate) const BUILTIN_NAMES: [&str; 4] =
    ["copy-polish", "sale-copy", "event-notice", "english-polish"];

/// `BUILTIN_NAMES` 와 같은 순서의 (제목 키, 설명 키, SKILL.md).
const SOURCES: [(&str, &str, &str); 4] = [
    (
        "L_SKILL_BUILTIN_COPY_POLISH_TITLE",
        "L_SKILL_BUILTIN_COPY_POLISH_DESC",
        include_str!("../../resources/skills/copy-polish.md"),
    ),
    (
        "L_SKILL_BUILTIN_SALE_COPY_TITLE",
        "L_SKILL_BUILTIN_SALE_COPY_DESC",
        include_str!("../../resources/skills/sale-copy.md"),
    ),
    (
        "L_SKILL_BUILTIN_EVENT_NOTICE_TITLE",
        "L_SKILL_BUILTIN_EVENT_NOTICE_DESC",
        include_str!("../../resources/skills/event-notice.md"),
    ),
    (
        "L_SKILL_BUILTIN_ENGLISH_POLISH_TITLE",
        "L_SKILL_BUILTIN_ENGLISH_POLISH_DESC",
        include_str!("../../resources/skills/english-polish.md"),
    ),
];

pub(crate) struct Builtin {
    pub(crate) name: &'static str,
    pub(crate) title_key: &'static str,
    pub(crate) desc_key: &'static str,
    /// 앞머리(`---` 사이, 줄마다 `\n`). 내보낼 때 `frontmatter::write` 로 제목·설명을 채운다.
    pub(crate) front: String,
    pub(crate) body: &'static str,
}

// 빌드에 박힌 고정 데이터라 첫 사용 때 한 번만 검사한다. 위반은 시험(builtin_tests)이 먼저 잡는다.
static ALL: LazyLock<Vec<Builtin>> = LazyLock::new(|| {
    BUILTIN_NAMES
        .iter()
        .zip(SOURCES)
        .map(|(&name, (title_key, desc_key, text))| {
            let (front, body) = split(text.as_bytes())
                .unwrap_or_else(|e| panic!("builtin skill {name}: frontmatter {e:?}"));
            let meta = read(&front).unwrap_or_else(|e| panic!("builtin skill {name}: {e:?}"));
            assert_eq!(meta.name, name, "builtin skill {name}: name differs");
            rules::check_fields(&meta, body)
                .unwrap_or_else(|e| panic!("builtin skill {name}: {}", e.for_log()));
            Builtin {
                name,
                title_key,
                desc_key,
                front,
                body,
            }
        })
        .collect()
});

/// 기본 4종(`BUILTIN_NAMES` 순서).
pub(crate) fn all() -> &'static [Builtin] {
    &ALL
}

/// 이름은 대소문자를 가리지 않고 비교한다(F15 무결성).
pub(crate) fn get(name: &str) -> Option<&'static Builtin> {
    all().iter().find(|b| b.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
#[path = "builtin_tests.rs"]
mod tests;
