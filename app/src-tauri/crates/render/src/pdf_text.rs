//! PDF 글자(render.md R4): 포함 가능한 폰트의 런은 krilla 글리프(서브셋 포함 + ToUnicode 로 선택·검색
//! 가능)로, 포함 금지 폰트의 런은 raster 와 같은 글리프 윤곽 경로로 바꾼다(텍스트 선택 불가).
//! 글리프 자리는 scene 의 PlacedGlyph 그대로 — 진행폭은 다음 글리프 자리와의 차이다.

use krilla::geom::Point;
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use ttf_parser::Face;

use crate::glyph::{self, GlyphError};
use crate::layout::FontKey;
use crate::pdf::{PdfError, PdfFont};
use crate::scene::GlyphRun;

/// 런 하나의 준비 결과. Path(None) = 그릴 윤곽이 없음(빈 런·공백뿐).
pub(crate) enum RunPrep<'a> {
    Text(TextRun<'a>),
    Path(Option<tiny_skia::Path>),
}

pub(crate) struct TextRun<'a> {
    font: Font,
    start: Point,
    glyphs: Vec<KrillaGlyph>,
    text: &'a str,
    size: f32,
}

impl TextRun<'_> {
    /// 지금 표면의 칠로 그린다.
    pub(crate) fn draw(&self, s: &mut Surface<'_>) {
        let font = self.font.clone();
        s.draw_glyphs(self.start, &self.glyphs, font, self.text, self.size, false);
    }
}

/// 런 폰트 목록과 읽은 krilla 폰트(키·폰트·글리프 수), 윤곽선으로 바꾼 폰트(처음 쓴 순서).
pub(crate) struct Fonts<'a> {
    list: &'a [PdfFont<'a>],
    loaded: Vec<(FontKey, Font, u32)>,
    pub(crate) outlined: Vec<FontKey>,
}

impl<'a> Fonts<'a> {
    pub(crate) fn new(list: &'a [PdfFont<'a>]) -> Self {
        Self {
            list,
            loaded: Vec::new(),
            outlined: Vec::new(),
        }
    }

    pub(crate) fn run<'r>(&mut self, run: &'r GlyphRun) -> Result<RunPrep<'r>, PdfError> {
        let key = || run.font.clone();
        let f = self
            .list
            .iter()
            .find(|f| f.key == run.font)
            .ok_or_else(|| PdfError::NoFont(key()))?;
        if !f.embeddable {
            if !self.outlined.contains(&run.font) {
                self.outlined.push(key());
            }
            let path = glyph::run_path(f.bytes, run).map_err(|e| match e {
                GlyphError::BrokenFont => PdfError::BrokenFont(key()),
                GlyphError::BadId(id) => PdfError::BadGlyph { font: key(), id },
            })?;
            return Ok(RunPrep::Path(path));
        }
        let (font, count) = self.load(f)?;
        let Some(first) = run.glyphs.first() else {
            return Ok(RunPrep::Path(None));
        };
        let start = Point::from_xy(first.x, first.y);
        Ok(RunPrep::Text(TextRun {
            font,
            start,
            glyphs: krilla_glyphs(run, start, count)?,
            text: &run.text,
            size: run.size,
        }))
    }

    /// 같은 키는 한 번만 읽는다(PDF 안 폰트 하나).
    fn load(&mut self, f: &PdfFont<'_>) -> Result<(Font, u32), PdfError> {
        if let Some((_, font, count)) = self.loaded.iter().find(|(k, ..)| *k == f.key) {
            return Ok((font.clone(), *count));
        }
        let broken = || PdfError::BrokenFont(f.key.clone());
        let count = Face::parse(f.bytes, 0)
            .map_err(|_| broken())?
            .number_of_glyphs();
        let font = Font::new(f.bytes.to_vec().into(), 0).ok_or_else(broken)?;
        let count = u32::from(count);
        self.loaded.push((f.key.clone(), font.clone(), count));
        Ok((font, count))
    }
}

/// 런 글리프 → krilla 글리프(글자 크기 배수 단위, start 기준). count = 폰트의 글리프 수.
/// 마지막 글리프의 진행폭은 0 — 뒤에 이어 놓을 글리프가 없어 자리가 바뀌지 않는다.
fn krilla_glyphs(run: &GlyphRun, start: Point, count: u32) -> Result<Vec<KrillaGlyph>, PdfError> {
    let len = run.text.len();
    let mut glyphs = Vec::with_capacity(run.glyphs.len());
    // 뒤에서 한 번 훑는다. next = 바로 뒤 글리프의 (cluster, x, 범위 끝).
    let mut next: Option<(usize, f32, usize)> = None;
    for g in run.glyphs.iter().rev() {
        if g.id >= count {
            let font = run.font.clone();
            return Err(PdfError::BadGlyph { font, id: g.id });
        }
        // krilla 셰이퍼와 같은 규약: 같은 cluster 의 글리프는 같은 범위, 범위 끝은 다음 cluster(없으면 런 끝).
        let end = match next {
            Some((c, _, e)) if c == g.cluster => e,
            Some((c, _, _)) if c > g.cluster => c,
            _ => len,
        };
        let text_range = g.cluster..end;
        if g.cluster >= len || run.text.get(text_range.clone()).is_none() {
            let font = run.font.clone();
            return Err(PdfError::BadCluster { font });
        }
        let next_x = next.map_or(g.x, |(_, x, _)| x);
        next = Some((g.cluster, g.x, end));
        glyphs.push(KrillaGlyph {
            glyph_id: GlyphId::new(g.id),
            text_range,
            x_advance: (next_x - g.x) / run.size,
            x_offset: 0.0,
            y_offset: (start.y - g.y) / run.size,
            y_advance: 0.0,
            location: None,
        });
    }
    glyphs.reverse();
    Ok(glyphs)
}
