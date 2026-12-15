//! skills::frontmatter 의 줄 규칙: 앞머리 줄을 훑어 우리 키의 줄 범위·값을 찾고 깨짐을 판정한다(s56-structure §2-1).
//! 받는 줄 꼴(허용 목록)은 frontmatter_guard.rs 머리 주석.

use std::collections::HashSet;
use std::ops::Range;

use super::values::{scalar, strip_comment};
use super::{FrontError, KEYS};

const BROKEN_META: FrontError = FrontError::Broken("metadata not a mapping");
/// 홑 `\r`(CRLF 는 split 이 이미 LF 로 바꿈)·NEL·줄/문단 구분자는 YAML 해석기마다 줄 경계가 달라 거부한다.
const ODD_BREAKS: [char; 4] = ['\r', '\u{85}', '\u{2028}', '\u{2029}'];

/// 읽은 키 한 개: 줄 범위(키 줄 + 이어지는 값 줄)·들여쓰기·값.
pub(super) struct Entry {
    pub(super) lines: Range<usize>,
    pub(super) indent: usize,
    pub(super) value: String,
}

pub(super) struct Scan<'a> {
    pub(super) lines: Vec<&'a str>,
    pub(super) name: Option<Entry>,
    pub(super) description: Option<Entry>,
    /// metadata 블록 끝(새 앱 칸을 넣을 자리)과 자식 들여쓰기.
    pub(super) meta: Option<(usize, Option<usize>)>,
    pub(super) fields: [Option<Entry>; 4],
}

/// 최상위는 `key: value` 줄만(중복 키 거부). `name`·`description`·`metadata` 와 그 아래 앱 칸만 값을 읽는다.
pub(super) fn scan(front: &str) -> Result<Scan<'_>, FrontError> {
    if front.contains(ODD_BREAKS) {
        return Err(FrontError::Broken("stray line break"));
    }
    let lines: Vec<&str> = front.split_inclusive('\n').collect();
    guard::guard(&lines)?;
    let mut scan = Scan {
        lines: Vec::new(),
        name: None,
        description: None,
        meta: None,
        fields: Default::default(),
    };
    let mut seen = HashSet::new();
    let mut i = 0;
    while let Some(raw) = lines.get(i) {
        let text = tidy(raw);
        if text.is_empty() || text.starts_with('#') {
            i += 1;
            continue;
        }
        if raw.starts_with(' ') {
            return Err(FrontError::Broken("top level indent"));
        }
        let (key, value) = key_value(text).ok_or(FrontError::Broken("top level not a mapping"))?;
        if !seen.insert(key) {
            return Err(FrontError::Broken("duplicate key"));
        }
        let end = span_end(&lines, i + 1, 0);
        let more = lines.get(i + 1..end).unwrap_or_default();
        let entry = |value| Entry {
            lines: i..end,
            indent: 0,
            value,
        };
        match key {
            "name" => scan.name = Some(entry(scalar(value, more)?)),
            "description" => scan.description = Some(entry(scalar(value, more)?)),
            "metadata" => scan_meta(&lines, i..end, value, &mut scan)?,
            _ => {}
        }
        i = end;
    }
    scan.lines = lines;
    Ok(scan)
}

/// metadata 는 문자열 → 문자열 맵만(흐름 꼴·스칼라·중첩 값·들여쓰기 어긋남 → 깨짐).
fn scan_meta(
    lines: &[&str],
    block: Range<usize>,
    value: &str,
    scan: &mut Scan,
) -> Result<(), FrontError> {
    if !strip_comment(value).is_empty() {
        return Err(BROKEN_META);
    }
    let mut child = None;
    let mut seen = HashSet::new();
    let mut i = block.start + 1;
    while let Some(raw) = lines.get(i).filter(|_| i < block.end) {
        let body = tidy(raw);
        if body.is_empty() || body.starts_with('#') {
            i += 1;
            continue;
        }
        let indent = indent_of(raw);
        if indent != *child.get_or_insert(indent) {
            return Err(FrontError::Broken("metadata indent"));
        }
        let (key, value) = key_value(body).ok_or(BROKEN_META)?;
        if !seen.insert(key) {
            return Err(FrontError::Broken("duplicate key"));
        }
        let stop = span_end(lines, i + 1, indent);
        let value = scalar(value, lines.get(i + 1..stop).unwrap_or_default())?;
        let slot = KEYS.iter().position(|k| *k == key);
        if let Some(field) = slot.and_then(|s| scan.fields.get_mut(s)) {
            *field = Some(Entry {
                lines: i..stop,
                indent,
                value,
            });
        }
        i = stop;
    }
    scan.meta = Some((block.end, child));
    Ok(())
}

/// `key: value`·`key:` 줄을 나눈다(값은 앞뒤 스페이스 없이). 주석 줄·콜론 없는 줄은 None.
pub(super) fn key_value(text: &str) -> Option<(&str, &str)> {
    if text.starts_with('#') {
        return None;
    }
    let (key, value) = text
        .split_once(": ")
        .or_else(|| Some((text.strip_suffix(':')?, "")))?;
    let key = key.trim_end_matches(' ');
    (!key.is_empty()).then_some((key, value.trim_matches(' ')))
}

/// 줄 끝 `\n` 과 앞뒤 스페이스를 뗀다(유니코드 공백은 글자로 남김).
pub(super) fn tidy(line: &str) -> &str {
    line.strip_suffix('\n').unwrap_or(line).trim_matches(' ')
}

/// `from` 부터 들여쓰기가 `indent` 보다 깊은 줄이 이어지는 끝(뒤따르는 빈 줄은 넣지 않음).
/// 얕은 주석 줄은 블록을 끊지 않고 건너뛴다(더 깊은 `#` 줄은 블록 글일 수 있어 그대로 넣음).
fn span_end(lines: &[&str], from: usize, indent: usize) -> usize {
    let mut end = from;
    for (i, l) in lines.iter().enumerate().skip(from) {
        let t = tidy(l);
        if t.is_empty() {
            continue;
        }
        if indent_of(l) <= indent {
            if t.starts_with('#') {
                continue;
            }
            break;
        }
        end = i + 1;
    }
    end
}

pub(super) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

#[path = "frontmatter_guard.rs"]
mod guard;
