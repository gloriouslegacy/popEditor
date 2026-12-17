//! PC 폰트 파일의 헤더만 읽어 face 요약을 낸다(명세 F20, 구조안 s8 §4-3).
//! 파일은 호출부가 열고 범위 읽기 함수만 넘긴다 — 이 크레이트는 fs 를 모른다.
//! 읽는 것: 모음 헤더·테이블 디렉터리·head·name·OS/2·cmap·post 앞 32바이트(기울임 각도, font_info 와 같은 판정).

use crate::font_info::family;
use ttf_parser::os2::{Style, Table as Os2};
use ttf_parser::{cmap, head, name, Permissions};

/// 테이블 하나를 한 번에 읽는 상한 — 넘으면 손상 face. 파서 방어용이라 limits.json 값이 아니다.
const MAX_TABLE_BYTES: usize = 4 << 20;

/// 한글 지원 판정 글자(명세 F20 — 둘 다 cmap 에 있어야 함).
const HANGUL_PROBES: [char; 2] = ['\u{AC00}', '\u{D7A3}'];

/// PC 폰트 목록에서 빼는 이유. 손상은 `Broken` 으로 따로 낸다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// fsType 제한 라이선스(bit 1, 0x0002).
    Restricted,
    /// fsType 비트맵 전용(bit 9, 0x0200).
    BitmapOnly,
    /// fsType 부분 넣기 금지(bit 8, 0x0100) — PDF 출력이 늘 서브셋이라 뺀다.
    NoSubset,
    /// OS/2 가 없거나 fsType 을 해석할 수 없다(font_info 가 윤곽선으로 보는 것과 같은 쪽).
    FsTypeUnknown,
    /// 기울임·사체 — 앱 폰트 참조가 패밀리+굵기뿐이라 보통 face 와 부딪힌다(F20 가정).
    Italic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceSummary {
    /// 모음(TTC) 안 번호, 단일 파일은 0.
    pub index: u32,
    /// font_info 와 같은 규칙(ID 16 → ID 1, 영어(미국) 먼저).
    pub family: String,
    pub weight: u16,
    pub italic: bool,
    /// OS/2 fsType 원래 값(OS/2 를 못 읽으면 없음).
    pub fs_type: Option<u16>,
    /// U+AC00·U+D7A3 둘 다 글리프가 있다.
    pub hangul: bool,
    /// fvar 테이블이 있다(기본 인스턴스로 쓴다).
    pub variable: bool,
    pub skip: Option<Skip>,
}

/// 읽을 수 없는 face — 파일 전체가 깨졌으면 번호 0 하나.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Broken {
    pub index: u32,
}

/// `len` 은 파일 크기, `read_range(offset, len)` 은 정확히 그만큼의 바이트(못 읽으면 None).
/// 모음은 앞에서 `max_faces` 개까지만 보고 나머지는 무시한다.
pub fn scan_faces<F>(len: u64, max_faces: u32, read_range: F) -> Vec<Result<FaceSummary, Broken>>
where
    F: FnMut(u64, usize) -> Option<Vec<u8>>,
{
    let mut r = Reader {
        len,
        read: read_range,
    };
    let Some(offsets) = r.face_offsets(max_faces) else {
        return vec![Err(Broken { index: 0 })];
    };
    offsets
        .into_iter()
        .zip(0u32..)
        .map(|(at, index)| r.face(at, index).ok_or(Broken { index }))
        .collect()
}

struct Record {
    tag: [u8; 4],
    offset: u64,
    len: usize,
}

struct Reader<F> {
    len: u64,
    read: F,
}

impl<F: FnMut(u64, usize) -> Option<Vec<u8>>> Reader<F> {
    fn get(&mut self, offset: u64, n: usize) -> Option<Vec<u8>> {
        if n > MAX_TABLE_BYTES || offset.checked_add(u64::try_from(n).ok()?)? > self.len {
            return None;
        }
        (self.read)(offset, n).filter(|b| b.len() == n)
    }

    fn face_offsets(&mut self, max_faces: u32) -> Option<Vec<u64>> {
        let header = self.get(0, 12)?;
        if header.get(..4)? != b"ttcf" {
            return Some(vec![0]);
        }
        let total = be32(&header, 8)?;
        if total == 0 {
            return None;
        }
        let count = usize::try_from(total.min(max_faces)).ok()?;
        let table = self.get(12, count.checked_mul(4)?)?;
        let (offsets, _) = table.as_chunks::<4>();
        Some(
            offsets
                .iter()
                .map(|c| u32::from_be_bytes(*c).into())
                .collect(),
        )
    }

    fn face(&mut self, at: u64, index: u32) -> Option<FaceSummary> {
        let dir = self.directory(at)?;
        head::Table::parse(&self.table(&dir, b"head", usize::MAX)??)?;
        let family = family(name::Table::parse(&self.table(&dir, b"name", usize::MAX)??)?.names)?;
        let os2_bytes = self.table(&dir, b"OS/2", usize::MAX)?;
        let cmap_bytes = self.table(&dir, b"cmap", usize::MAX)?;
        let post = self.table(&dir, b"post", 32)?;
        let os2 = os2_bytes.as_deref().and_then(Os2::parse);
        let italic = os2.is_some_and(|t| t.style() != Style::Normal)
            || post.as_deref().is_some_and(post_italic);
        Some(FaceSummary {
            index,
            family,
            weight: os2.map(|t| t.weight()).unwrap_or_default().to_number(),
            italic,
            fs_type: os2.and(os2_bytes.as_deref()).and_then(|b| be16(b, 8)),
            hangul: cmap_bytes
                .as_deref()
                .and_then(cmap::Table::parse)
                .is_some_and(|c| HANGUL_PROBES.iter().all(|&ch| has_glyph(&c, ch))),
            variable: dir.iter().any(|t| &t.tag == b"fvar"),
            skip: skip(os2, italic),
        })
    }

    fn directory(&mut self, at: u64) -> Option<Vec<Record>> {
        let header = self.get(at, 12)?;
        if !matches!(be32(&header, 0)?, 0x0001_0000 | 0x4F54_544F | 0x7472_7565) {
            return None;
        }
        let count = usize::from(be16(&header, 4)?);
        let records = self.get(at.checked_add(12)?, count * 16)?;
        let (records, _) = records.as_chunks::<16>();
        records
            .iter()
            .map(|c| {
                Some(Record {
                    tag: c.get(..4)?.try_into().ok()?,
                    offset: be32(c, 8)?.into(),
                    len: usize::try_from(be32(c, 12)?).ok()?,
                })
            })
            .collect()
    }

    /// 바깥 None = 손상(읽기 실패·상한 넘음), 안쪽 None = 테이블 없음. 앞 `max` 바이트까지만 읽는다.
    fn table(&mut self, dir: &[Record], tag: &[u8; 4], max: usize) -> Option<Option<Vec<u8>>> {
        match dir.iter().find(|t| &t.tag == tag) {
            None => Some(None),
            Some(t) => self.get(t.offset, t.len.min(max)).map(Some),
        }
    }
}

/// ttf-parser `Face::italic_angle` 과 같은 판정(post 32바이트 미만·모르는 판이면 0).
fn post_italic(post: &[u8]) -> bool {
    post.len() >= 32
        && matches!(
            be32(post, 0),
            Some(0x0001_0000 | 0x0002_0000 | 0x0002_5000 | 0x0003_0000 | 0x0004_0000)
        )
        && be32(post, 4).is_some_and(|angle| angle != 0)
}

/// ttf-parser `Face::glyph_index` 처럼 첫 유니코드 subtable 의 결과, .notdef(0)는 없음.
fn has_glyph(cmap: &cmap::Table, ch: char) -> bool {
    cmap.subtables
        .into_iter()
        .filter(|s| s.is_unicode())
        .find_map(|s| s.glyph_index(u32::from(ch)))
        .is_some_and(|g| g.0 != 0)
}

/// font_info 의 `Embedding::Outline` 판정과 같은 순서로 이유 하나를 고른다.
fn skip(os2: Option<Os2>, italic: bool) -> Option<Skip> {
    let Some((t, Some(permissions))) = os2.map(|t| (t, t.permissions())) else {
        return Some(Skip::FsTypeUnknown);
    };
    if permissions == Permissions::Restricted {
        Some(Skip::Restricted)
    } else if !t.is_outline_embedding_allowed() {
        Some(Skip::BitmapOnly)
    } else if !t.is_subsetting_allowed() {
        Some(Skip::NoSubset)
    } else {
        italic.then_some(Skip::Italic)
    }
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        b.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

pub(crate) fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        b.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

#[cfg(test)]
#[path = "font_scan_tests.rs"]
mod tests;
