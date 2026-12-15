//! skills::frontmatter 의 줄 꼴 허용 목록(frontmatter_lines.rs 의 자식, s56-structure §2-1).
//! 받는 줄만(그 밖은 깨짐): 빈 줄·`#` 주석·`키:`/`키: 값`·`- 값`/`- 키: 값`/`-`. 들여쓰기·자르기는 스페이스만, 블록 본문 밖 탭 거부.
//! 키는 따옴표 없는 `[A-Za-z0-9_.-]+` 뒤 `:` + 줄 끝·스페이스. 값은 빈 값·블록 머리(`|`·`>` + `-`/`+`)·한 줄에서 닫히는
//! 따옴표·흐름 꼴(따옴표 밖 `& * !` 거부)·평문(첫 글자 `& * ! | > ' " % @ [ { ?`·백틱 아님, `: `·끝 `:`·맨 앞 `- ` 없음).
//! 주석은 값 뒤 ` #` 만. 블록 본문은 그대로, 평문 값 아래 더 깊은 줄은 이어지는 평문(첫 글자 `& * !` 아님), 빈 값 아래 줄은 같은 줄 규칙.

use super::super::values::{quoted, strip_comment, HEADER, QUOTE};
use super::super::FrontError;

const ALIAS: FrontError = FrontError::Broken("alias anchor or tag");
const TAB: FrontError = FrontError::Broken("tab outside block");
const FLOW: FrontError = FrontError::Broken("flow form");
const LINE: FrontError = FrontError::Broken("line form");

/// 줄 규칙이 본 값 꼴: 아래 더 깊은 줄을 평문 이어짐·블록 본문으로 볼지, 다시 줄 규칙으로 볼지.
enum Node {
    Done,
    Plain,
    Block,
}

/// 앞 줄 값에 딸린 더 깊은 줄: 평문 이어짐(키·`- ` 의 노드 칸보다 깊음)·블록 본문(첫 글 줄 들여쓰기 아래로 가면 끝).
/// `cut` 은 주석(평문 값 뒤 ` #`·주석 줄·블록 본문보다 얕은 `#` 줄)을 지났다는 표시 — YAML 은 거기서 값을 끝내
/// 뒤따르는 이어짐·본문 줄을 다르게 읽으므로 그런 줄은 깨짐.
#[derive(Clone, Copy)]
enum Hold {
    Plain {
        over: usize,
        cut: bool,
    },
    Block {
        over: usize,
        base: Option<usize>,
        cut: bool,
    },
}

/// 허용 목록 검사(F15 YAML 별칭 거부·애매하면 거부, 메인 결정 2026-12-15). 받는 꼴은 이 파일 머리 주석.
pub(super) fn guard(lines: &[&str]) -> Result<(), FrontError> {
    let mut hold = None;
    for raw in lines {
        let text = raw.strip_suffix('\n').unwrap_or(raw);
        let body = text.trim_start_matches(' ');
        let indent = text.len() - body.len();
        if let Some(Hold::Block { over, base, cut }) = &mut hold {
            if body.is_empty() || (indent > *over && indent >= *base.get_or_insert(indent)) {
                if *cut && !body.is_empty() {
                    return Err(FrontError::Broken("block indent"));
                }
                continue;
            }
        }
        if text.contains('\t') {
            return Err(TAB);
        }
        if body.is_empty() {
            continue;
        }
        if body.starts_with('#') {
            if let Some(Hold::Plain { cut, .. } | Hold::Block { cut, .. }) = &mut hold {
                *cut = true;
            }
            continue;
        }
        match &mut hold {
            Some(Hold::Plain { over, cut }) if indent > *over => {
                if *cut {
                    return Err(FrontError::Broken("plain after comment"));
                }
                if body.starts_with(['&', '*', '!']) {
                    return Err(ALIAS);
                }
                plain(body)?;
                *cut = body.contains(" #");
            }
            _ => hold = entry(body, indent)?,
        }
    }
    Ok(())
}

/// 블록 본문·평문 이어짐 밖의 줄 하나(`- ` 항목·키 줄·맨 값). 다음 더 깊은 줄을 어떻게 볼지 돌려준다.
fn entry(body: &str, indent: usize) -> Result<Option<Hold>, FrontError> {
    let item = body
        .strip_prefix('-')
        .filter(|r| r.is_empty() || r.starts_with(' '));
    let rest = item.map_or(body, |r| r.trim_start_matches(' '));
    let col = indent + body.len() - rest.len();
    let value = key_line(rest).unwrap_or(rest);
    Ok(match node(value)? {
        Node::Done => None,
        Node::Plain => Some(Hold::Plain {
            over: col,
            cut: value.contains(" #"),
        }),
        Node::Block => Some(Hold::Block {
            over: col,
            base: None,
            cut: false,
        }),
    })
}

/// 줄 안의 값 하나(앞 스페이스 뗀 것)가 받는 꼴인지 본다(이 파일 머리 주석).
fn node(value: &str) -> Result<Node, FrontError> {
    match value.chars().next() {
        None | Some('#') => Ok(Node::Done),
        Some('|' | '>') => {
            let rest = value.get(1..).unwrap_or_default();
            let rest = rest.strip_prefix(['-', '+']).unwrap_or(rest);
            tail(rest).then_some(Node::Block).ok_or(HEADER)
        }
        Some(q @ ('"' | '\'')) => match quoted(value, q) {
            Some((_, rest)) if tail(rest) => Ok(Node::Done),
            _ => Err(QUOTE),
        },
        Some('[' | '{') => flow(value).map(|()| Node::Done),
        Some('&' | '*' | '!') => Err(ALIAS),
        Some('%' | '@' | '`' | '?') => Err(LINE),
        _ => plain(value).map(|()| Node::Plain),
    }
}

/// 평문 한 줄(값·이어지는 줄): 주석 앞 글에 `: `·끝 `:`·맨 앞 `- `·`: `(YAML 표지)가 있으면 거부.
fn plain(text: &str) -> Result<(), FrontError> {
    let text = strip_comment(text);
    let mut chars = text.chars();
    let lead = matches!(chars.next(), Some('-' | ':')) && chars.next().is_none_or(|c| c == ' ');
    if lead || text.contains(": ") || text.ends_with(':') {
        return Err(LINE);
    }
    Ok(())
}

/// 값 뒤 나머지가 스페이스뿐이거나 스페이스 + 주석인가.
fn tail(rest: &str) -> bool {
    let t = rest.trim_start_matches(' ');
    t.is_empty() || (t.len() < rest.len() && t.starts_with('#'))
}

/// `<키>:`·`<키>: <값>` 이면 값(앞 스페이스 뗌). 키는 따옴표 없는 `[A-Za-z0-9_.-]+` 만.
fn key_line(text: &str) -> Option<&str> {
    let end = text.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')))?;
    let after = text.get(end..)?.strip_prefix(':').filter(|_| end > 0)?;
    (after.is_empty() || after.starts_with(' ')).then(|| after.trim_start_matches(' '))
}

/// 한 줄 흐름 꼴: 따옴표는 노드 시작(`[`·`{`·`,`·`: ` 뒤)에서만 열리고 따옴표 밖 `&`·`*`·`!` 는 거부, 첫 괄호가
/// 닫히면 뒤는 주석만. 줄 끝(주석 앞)까지 닫히지 않으면 여러 줄 흐름 꼴이라 거부(해석기마다 달리 읽음).
fn flow(text: &str) -> Result<(), FrontError> {
    let (mut depth, mut start, mut quote) = (0usize, false, None);
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = quote {
            if c == '\\' && q == '"' {
                chars.next();
            } else if c == q && !(q == '\'' && chars.next_if(|&(_, n)| n == '\'').is_some()) {
                quote = None;
            }
            continue;
        }
        let spaced = chars.peek().is_none_or(|&(_, n)| n == ' ');
        match c {
            ' ' => {}
            '#' if text.get(..i).is_some_and(|b| b.ends_with(' ')) => break,
            '&' | '*' | '!' => return Err(ALIAS),
            '[' | '{' => (depth, start) = (depth + 1, true),
            ']' | '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let rest = text.get(i + 1..).unwrap_or_default();
                    return tail(rest).then_some(()).ok_or(FLOW);
                }
                start = false;
            }
            ',' => start = true,
            ':' if spaced => start = true,
            '"' | '\'' if start => (quote, start) = (Some(c), false),
            _ => start = false,
        }
    }
    Err(FrontError::Broken("multi-line flow"))
}

#[cfg(test)]
#[path = "frontmatter_guard_tests.rs"]
mod tests;
