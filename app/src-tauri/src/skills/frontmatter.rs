// skills::frontmatter: SKILL.md 앞머리(`---` 블록) 나누기·읽기·바꿔 쓰기(F15, s56-structure §2-1·§2-2).
// YAML 을 통째로 해석하지 않고 줄 단위로 우리 칸만 읽는다. 읽지 않는 줄은 바이트 그대로 둔다(T15.9).

use std::ops::Range;

use popeditor_core::limits;

use lines::{scan, Entry, Scan};
use values::{parse_where, quote};

const FENCE: &str = "---";
/// metadata 아래 앱 칸(값은 문자열, §2-2). 이 순서로 새 줄을 더한다.
const KEYS: [&str; 4] = [
    "popeditor-title",
    "popeditor-when",
    "popeditor-where",
    "popeditor-enabled",
];
/// metadata 블록을 새로 만들 때 자식 들여쓰기.
const NEW_INDENT: usize = 2;

/// 앞머리를 쓸 수 없는 까닭. 파일 이름은 부르는 쪽만 알아서 E_FILE_BROKEN·E_FILE_SIZE(_KIB) 로는 그쪽이 바꾼다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrontError {
    Missing,
    Unclosed,
    TooLarge,
    BadUtf8,
    /// 원인은 로그용 고정 문구(사용자 글을 싣지 않음).
    Broken(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum When {
    Auto,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Where {
    Both,
    Generate,
    Edit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Meta {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) title: String,
    pub(crate) when: When,
    pub(crate) place: Where,
    pub(crate) enabled: bool,
}

impl When {
    fn as_str(self) -> &'static str {
        match self {
            When::Auto => "auto",
            When::Manual => "manual",
        }
    }
}

impl Where {
    fn as_str(self) -> &'static str {
        match self {
            Where::Both => "generate,edit",
            Where::Generate => "generate",
            Where::Edit => "edit",
        }
    }
}

/// 첫 줄이 정확히 `---` 이면 다음 `---` 줄 앞까지가 앞머리다. 맨 앞 UTF-8 BOM(메모장 저장본)은 뗀다.
/// 앞머리의 CRLF 는 LF 로 맞추고 본문은 원문 그대로 — 다시 쓰면 앞머리 줄바꿈만 LF 로 저장된다(줄 내용은 그대로).
pub(crate) fn split(bytes: &[u8]) -> Result<(String, &str), FrontError> {
    let max = limits::get().skill_frontmatter_max_bytes;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut rest = fence_line(bytes).ok_or(FrontError::Missing)?;
    let mut size = 0;
    let mut front = String::new();
    let body = loop {
        if rest.is_empty() {
            return Err(FrontError::Unclosed);
        }
        if let Some(body) = fence_line(rest) {
            break body;
        }
        let n = rest
            .iter()
            .position(|&b| b == b'\n')
            .map_or(rest.len(), |i| i + 1);
        let (line, tail) = rest.split_at(n);
        size += n;
        if size > max {
            return Err(FrontError::TooLarge);
        }
        let line = std::str::from_utf8(line).map_err(|_| FrontError::BadUtf8)?;
        match line.strip_suffix("\r\n") {
            Some(text) => {
                front.push_str(text);
                front.push('\n');
            }
            None => front.push_str(line),
        }
        rest = tail;
    };
    let body = std::str::from_utf8(body).map_err(|_| FrontError::BadUtf8)?;
    Ok((front, body))
}

/// 앞머리(줄마다 `\n` 으로 끝남)와 본문을 SKILL.md 한 벌로 붙인다.
pub(crate) fn join(front: &str, body: &str) -> String {
    format!("{FENCE}\n{front}{FENCE}\n{body}")
}

/// `name`·`description` 은 필수. 앱 칸이 없으면 기본값, 값이 이상하면 기본값 + WARN(키 이름만, §2-2).
pub(crate) fn read(front: &str) -> Result<Meta, FrontError> {
    let scan = scan(front)?;
    let name = scan
        .name
        .as_ref()
        .ok_or(FrontError::Broken("missing name"))?;
    let description = scan
        .description
        .as_ref()
        .ok_or(FrontError::Broken("missing description"))?;
    let (meta, odd) = settle(&scan, name.value.clone(), description.value.clone(), true);
    if !odd.is_empty() {
        log::warn!(target: "skills", "skill metadata unknown value, using default keys={odd:?}");
    }
    Ok(meta)
}

/// 값이 바뀐 우리 칸만 `key: "…"` 한 줄로 갈아 끼운다. 없던 name·description 은 맨 앞,
/// 없던 앱 칸은 metadata 끝(metadata 가 없으면 앞머리 끝)에 더한다. 다른 줄은 바이트 그대로.
pub(crate) fn write(front: &str, meta: &Meta) -> Result<String, FrontError> {
    let scan = scan(front)?;
    let (now, _) = settle(&scan, meta.name.clone(), meta.description.clone(), false);
    let mut put: Vec<(usize, String)> = Vec::new();
    let mut cut: Vec<Range<usize>> = Vec::new();
    let mut replace = |entry: &Entry, key: &str, value: &str| {
        cut.push(entry.lines.clone());
        (entry.lines.start, line(entry.indent, key, value))
    };
    let mut tops = Vec::new();
    for (entry, key, value) in [
        (&scan.name, "name", &meta.name),
        (&scan.description, "description", &meta.description),
    ] {
        match entry {
            Some(e) if e.value == *value => {}
            Some(e) => tops.push(replace(e, key, value)),
            None => tops.push((0, line(0, key, value))),
        }
    }
    let enabled = if meta.enabled { "true" } else { "false" };
    let wanted = [
        (now.title != meta.title, meta.title.as_str()),
        (now.when != meta.when, meta.when.as_str()),
        (now.place != meta.place, meta.place.as_str()),
        (now.enabled != meta.enabled, enabled),
    ];
    let child = scan.meta.and_then(|(_, c)| c).unwrap_or(NEW_INDENT);
    let mut added = String::new();
    for ((changed, value), (entry, key)) in wanted.into_iter().zip(scan.fields.iter().zip(KEYS)) {
        match entry {
            _ if !changed => {}
            Some(e) => put.push(replace(e, key, value)),
            None => added.push_str(&line(child, key, value)),
        }
    }
    // 새 앱 칸은 같은 자리에 오는 다음 최상위 키 줄보다 앞서야 metadata 아래에 붙는다.
    match scan.meta {
        _ if added.is_empty() => {}
        Some((end, _)) => put.insert(0, (end, added)),
        None => put.push((scan.lines.len(), format!("metadata:\n{added}"))),
    }
    put.extend(tops);
    Ok(assemble(&scan.lines, &put, &cut))
}

/// `put` 글을 그 줄 앞에 끼우고 `cut` 줄은 뺀다. 끝 줄에 `\n` 이 없으면 뒤에 덧붙일 때만 붙인다.
fn assemble(lines: &[&str], put: &[(usize, String)], cut: &[Range<usize>]) -> String {
    let mut out = String::new();
    for i in 0..=lines.len() {
        for (_, text) in put.iter().filter(|(at, _)| *at == i) {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(text);
        }
        if let Some(l) = lines.get(i).filter(|_| !cut.iter().any(|r| r.contains(&i))) {
            out.push_str(l);
        }
    }
    out
}

fn fence_line(bytes: &[u8]) -> Option<&[u8]> {
    let tail = bytes.strip_prefix(FENCE.as_bytes())?;
    if tail.is_empty() {
        return Some(tail);
    }
    tail.strip_prefix(b"\n")
        .or_else(|| tail.strip_prefix(b"\r\n"))
}

/// 앱 칸을 Meta 로 읽는다. 이상한 값은 기본값(제목 = 주어진 name)으로 두고 그 키 이름을 돌려준다.
/// `cut` 이면 긴 제목을 상한 글자에서 자른다(메인 결정 2026-12-15). `write` 는 자르지 않은 값과 비교해 잘린 제목을 다시 쓴다.
fn settle(scan: &Scan, name: String, description: String, cut: bool) -> (Meta, Vec<&'static str>) {
    let mut odd = Vec::new();
    let max = cut.then(|| limits::get().skill_title_max_chars);
    let title = field(scan, 0, &mut odd, |v| {
        (!v.trim().is_empty()).then(|| v.chars().take(max.unwrap_or(usize::MAX)).collect())
    });
    let when = field(scan, 1, &mut odd, |v| match v.trim() {
        "auto" => Some(When::Auto),
        "manual" => Some(When::Manual),
        _ => None,
    });
    let place = field(scan, 2, &mut odd, parse_where);
    let enabled = field(scan, 3, &mut odd, |v| v.trim().parse::<bool>().ok());
    let meta = Meta {
        title: title.unwrap_or_else(|| name.clone()),
        name,
        description,
        when: when.unwrap_or(When::Manual),
        place: place.unwrap_or(Where::Both),
        enabled: enabled.unwrap_or(true),
    };
    (meta, odd)
}

fn field<T>(
    scan: &Scan,
    slot: usize,
    odd: &mut Vec<&'static str>,
    parse: impl Fn(&str) -> Option<T>,
) -> Option<T> {
    let value = parse(&scan.fields.get(slot)?.as_ref()?.value);
    if value.is_none() {
        odd.extend(KEYS.get(slot));
    }
    value
}

fn line(indent: usize, key: &str, value: &str) -> String {
    format!("{:indent$}{key}: {}\n", "", quote(value))
}

#[path = "frontmatter_lines.rs"]
mod lines;
#[path = "frontmatter_values.rs"]
mod values;

#[cfg(test)]
#[path = "frontmatter_tests.rs"]
mod tests;
