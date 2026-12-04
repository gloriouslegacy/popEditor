//! 텍스트 요소 → 줄·기준선·글꼴 런(render.md R1 layout, R2 줄바꿈·글자 배치 규칙).
//! 폰트는 호출자가 바이트로 준다(`FontSet`). 셰이핑 rustybuzz, 줄 나눔 후보 unicode-linebreak.

use crate::layout_chars::{ignorable, is_hangul, LINE_END_TRIM};
use rustybuzz::{Direction, Face, UnicodeBuffer};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::Range;
use unicode_linebreak::{linebreaks, BreakOpportunity};
use unicode_segmentation::UnicodeSegmentation;

/// R2 대체 순서(요소 폰트 다음). 없으면 요소 주 폰트의 .notdef.
const FALLBACK_FAMILIES: [&str; 2] = ["Pretendard", "Noto Sans KR"];
/// 한글을 UAX#14 AL 로 맞추는 대리 문자(R2 keep-all). 한글과 같은 3바이트라 바이트 위치가 그대로다.
const HANGUL_AS_AL: char = '\u{0800}';

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Center,
    Right,
}

/// 텍스트 요소 하나의 레이아웃 입력(요소 좌표계, px).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextInput {
    pub content: String,
    pub family: String,
    pub weight: u16,
    pub size: f32,
    /// 배수. 줄 높이 = line_height × size.
    pub line_height: f32,
    /// 상자 폭.
    pub width: f32,
    pub align: Align,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontKey {
    pub family: String,
    pub weight: u16,
}

/// (family, weight) → 폰트 바이트. render 는 파일·시스템 폰트를 보지 않는다.
#[derive(Debug, Default)]
pub struct FontSet<'a> {
    fonts: Vec<(FontKey, &'a [u8])>,
}

impl<'a> FontSet<'a> {
    pub fn insert(&mut self, family: &str, weight: u16, data: &'a [u8]) {
        let key = FontKey {
            family: family.to_owned(),
            weight,
        };
        self.fonts.push((key, data));
    }

    /// 같은 패밀리에서 가장 가까운 굵기(거리가 같으면 가벼운 쪽).
    fn nearest(&self, family: &str, weight: u16) -> Option<&(FontKey, &'a [u8])> {
        self.fonts
            .iter()
            .filter(|(k, _)| k.family == family)
            .min_by_key(|(k, _)| (k.weight.abs_diff(weight), k.weight))
    }
}

/// 글리프 하나(px). cluster = content 의 바이트 위치.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Glyph {
    pub id: u32,
    pub cluster: usize,
    pub x_advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
}

/// 같은 폰트로 그리는 글리프 묶음. width = 진행폭 합.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub font: FontKey,
    pub text_range: Range<usize>,
    pub width: f32,
    pub glyphs: Vec<Glyph>,
}

/// 줄 하나. text_range·width 는 줄 끝 공백·줄바꿈 문자를 뺀 값, x 는 정렬 반영.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub text_range: Range<usize>,
    pub x: f32,
    pub baseline_y: f32,
    pub width: f32,
    pub runs: Vec<Run>,
}

/// fallback = 요소 폰트가 아닌 글꼴(또는 .notdef)로 그린 글자가 하나라도 있다(파생값, 저장 안 함).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextLayout {
    pub lines: Vec<Line>,
    pub content_height: f32,
    pub fallback: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayoutError {
    /// size·line_height 가 양수가 아니거나 width 가 음수·유한수가 아니다.
    InvalidInput,
    /// 요소 폰트·Pretendard·Noto Sans KR 이 FontSet 에 하나도 없다.
    NoFont(FontKey),
    /// FontSet 의 바이트를 폰트로 읽을 수 없다.
    BrokenFont(FontKey),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput => f.write_str("layout input out of range"),
            Self::NoFont(k) => write!(f, "no font for family={:?} weight={}", k.family, k.weight),
            Self::BrokenFont(k) => write!(f, "bad font family={:?} weight={}", k.family, k.weight),
        }
    }
}

impl std::error::Error for LayoutError {}

type Chain<'a> = Vec<(FontKey, Face<'a>)>;

/// R2 규칙으로 줄을 나누고 줄별 x·기준선·글꼴 런을 계산한다.
pub fn layout(input: &TextInput, fonts: &FontSet) -> Result<TextLayout, LayoutError> {
    let finite = [input.size, input.line_height, input.width]
        .iter()
        .all(|v| v.is_finite());
    if !finite || input.size <= 0.0 || input.line_height <= 0.0 || input.width < 0.0 {
        return Err(LayoutError::InvalidInput);
    }
    let chain = load_chain(input, fonts)?;
    let text = input.content.as_str();
    let (glyphs, missing) = shape_runs(text, &chain, input.size);
    // cum[i] = cluster < i 인 글리프 진행폭 합 → 범위 폭 = cum[b] - cum[a].
    let mut cum = vec![0.0f64; text.len() + 1];
    for (_, g) in &glyphs {
        cum[g.cluster + 1] += f64::from(g.x_advance);
    }
    let mut acc = 0.0;
    for c in cum.iter_mut() {
        acc += *c;
        *c = acc;
    }
    let face = &chain[0].1;
    let scale = input.size / face.units_per_em() as f32;
    let hhea = face.tables().hhea;
    let (asc, desc) = (
        f32::from(hhea.ascender) * scale,
        -f32::from(hhea.descender) * scale,
    );
    let line_h = input.line_height * input.size;
    let first = (line_h - (asc + desc)) / 2.0 + asc;
    let mut lines: Vec<Line> = break_lines(text, &cum, input.width)
        .into_iter()
        .map(|r| build_line(text, r, &cum, &glyphs, &chain))
        .collect();
    for (i, line) in lines.iter_mut().enumerate() {
        line.baseline_y = first + i as f32 * line_h;
        line.x = match input.align {
            Align::Left => 0.0,
            Align::Center => (input.width - line.width) / 2.0,
            Align::Right => input.width - line.width,
        };
    }
    Ok(TextLayout {
        content_height: lines.len() as f32 * line_h,
        lines,
        // 그릴 글자가 없으면(빈 내용) 대체도 없다.
        fallback: missing
            || (chain[0].0.family != input.family && text.chars().any(|c| !ignorable(c))),
    })
}

/// [요소 폰트, Pretendard, Noto Sans KR] 중 FontSet 에 있는 것(가장 가까운 굵기). [0] = 주 폰트.
fn load_chain<'a>(input: &TextInput, fonts: &FontSet<'a>) -> Result<Chain<'a>, LayoutError> {
    let mut chain: Chain<'a> = Vec::new();
    for family in std::iter::once(input.family.as_str()).chain(FALLBACK_FAMILIES) {
        let Some((key, data)) = fonts.nearest(family, input.weight) else {
            continue;
        };
        if chain.iter().any(|(k, _)| k == key) {
            continue;
        }
        let face = Face::from_slice(data, 0).ok_or_else(|| LayoutError::BrokenFont(key.clone()))?;
        chain.push((key.clone(), face));
    }
    if chain.is_empty() {
        let key = FontKey {
            family: input.family.clone(),
            weight: input.weight,
        };
        return Err(LayoutError::NoFont(key));
    }
    Ok(chain)
}

/// 글자(grapheme)마다 글리프가 다 있는 첫 폰트를 골라 런으로 묶고 셰이핑한다. 반환 = (글꼴 번호, 글리프) cluster 순, 대체 여부.
fn shape_runs(text: &str, chain: &Chain, size: f32) -> (Vec<(usize, Glyph)>, bool) {
    let mut runs: Vec<(usize, Range<usize>)> = Vec::new();
    let mut missing = false;
    for (i, g) in text.grapheme_indices(true) {
        let found = chain.iter().position(|(_, f)| {
            g.chars()
                .all(|c| ignorable(c) || f.glyph_index(c).is_some())
        });
        missing |= found != Some(0);
        let fi = found.unwrap_or(0);
        match runs.last_mut() {
            Some((f, r)) if *f == fi => r.end = i + g.len(),
            _ => runs.push((fi, i..i + g.len())),
        }
    }
    let mut out = Vec::new();
    for (fi, r) in runs {
        let face = &chain[fi].1;
        let mut buf = UnicodeBuffer::new();
        buf.push_str(&text[r.clone()]);
        buf.guess_segment_properties();
        // shortcut: 양방향(RTL) 미지원 — 모두 왼→오른쪽. 아랍어·히브리어 요구가 생기면 줄 안 재배열 추가.
        buf.set_direction(Direction::LeftToRight);
        let res = rustybuzz::shape(face, &[], buf);
        let scale = size / face.units_per_em() as f32;
        let glyphs = res.glyph_infos().iter().zip(res.glyph_positions());
        out.extend(glyphs.map(|(info, p)| {
            let glyph = Glyph {
                id: info.glyph_id,
                cluster: r.start + info.cluster as usize,
                x_advance: p.x_advance as f32 * scale,
                x_offset: p.x_offset as f32 * scale,
                y_offset: p.y_offset as f32 * scale,
            };
            (fi, glyph)
        }));
    }
    (out, missing)
}

/// 줄 나눔 후보(바이트 위치, 강제 여부). 한글은 AL 로 맞춰 어절 단위.
fn break_candidates(text: &str) -> Vec<(usize, bool)> {
    let al: String = text
        .chars()
        .map(|c| if is_hangul(c) { HANGUL_AS_AL } else { c })
        .collect();
    debug_assert_eq!(al.len(), text.len());
    linebreaks(&al)
        .map(|(i, o)| (i, o == BreakOpportunity::Mandatory))
        .collect()
}

/// 줄 끝 공백(스페이스·탭)·줄바꿈 문자를 뺀 끝 위치와 폭.
fn visible(text: &str, cum: &[f64], a: usize, b: usize) -> (usize, f64) {
    let end = a + text[a..b].trim_end_matches(LINE_END_TRIM).len();
    (end, cum[end] - cum[a])
}

/// 탐욕 줄 나눔: 후보에서 나누고, 혼자서도 넘치는 어절은 글자 경계에서 나눈다.
fn break_lines(text: &str, cum: &[f64], width: f32) -> Vec<Range<usize>> {
    let fits = |a: usize, b: usize| visible(text, cum, a, b).1 <= f64::from(width);
    let (mut lines, mut start, mut last) = (Vec::new(), 0, 0);
    for (pos, hard) in break_candidates(text) {
        if last > start && !fits(start, pos) {
            lines.push(start..last);
            start = last;
        }
        if !fits(start, pos) {
            let (base, mut prev) = (start, start);
            for (i, g) in text[base..pos].grapheme_indices(true) {
                let g_end = base + i + g.len();
                // 공백은 줄 끝에 걸어 둔다(폭에 안 셈) — 공백 앞에서 나누지 않는다.
                let hanging = g.trim_matches(LINE_END_TRIM).is_empty();
                if prev > start && !hanging && !fits(start, g_end) {
                    lines.push(start..prev);
                    start = prev;
                }
                prev = g_end;
            }
        }
        last = pos;
        if hard {
            lines.push(start..pos);
            start = pos;
        }
    }
    if lines.is_empty() {
        lines.push(0..0);
    }
    lines
}

/// 줄 범위의 글리프를 글꼴별 런으로 묶는다(x·기준선은 호출자가 채움).
fn build_line(
    text: &str,
    r: Range<usize>,
    cum: &[f64],
    glyphs: &[(usize, Glyph)],
    chain: &Chain,
) -> Line {
    let (end, width) = visible(text, cum, r.start, r.end);
    let lo = glyphs.partition_point(|(_, g)| g.cluster < r.start);
    let hi = glyphs.partition_point(|(_, g)| g.cluster < end);
    let mut runs: Vec<Run> = Vec::new();
    for (fi, g) in &glyphs[lo..hi] {
        let font = &chain[*fi].0;
        match runs.last_mut() {
            Some(run) if run.font == *font => {
                run.width += g.x_advance;
                run.glyphs.push(*g);
            }
            prev => {
                if let Some(run) = prev {
                    run.text_range.end = g.cluster;
                }
                let text_range = g.cluster..end;
                runs.push(Run {
                    font: font.clone(),
                    text_range,
                    width: g.x_advance,
                    glyphs: vec![*g],
                });
            }
        }
    }
    Line {
        text_range: r.start..end,
        x: 0.0,
        baseline_y: 0.0,
        width: width as f32,
        runs,
    }
}
