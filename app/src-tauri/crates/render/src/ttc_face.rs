//! 폰트 모음(TTC)에서 face 하나를 떼어 독립 TTF/OTF 바이트로 만든다(명세 F20, 구조안 s8 §4-3).
//! 그 face 의 테이블 디렉터리가 가리키는 테이블만 새 sfnt 로 다시 배치한다 — 다른 face 와
//! 공유한 테이블도 그대로 복사한다. 화면·index.json·render 가 0번 face 만 알면 되게 하려는 것.

use crate::font_scan::be32;
use std::fmt;
use ttf_parser::{fonts_in_collection, FaceParsingError, RawFace};

/// 앱 크레이트가 E_FILE_BROKEN 으로 매핑한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TtcError {
    /// 모음 헤더·테이블 디렉터리를 읽을 수 없거나 번호가 범위 밖(`FaceIndexOutOfBounds`).
    Parse(FaceParsingError),
    /// 테이블이 파일 밖이거나 다른 테이블과 겹친다.
    BadTable([u8; 4]),
    /// 다시 배치한 결과가 입력보다 크다(4바이트 정렬 채움 때문에 생길 수 있음).
    TooLarge,
}

impl fmt::Display for TtcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "font collection parse failed: {e}"),
            Self::BadTable(tag) => write!(
                f,
                "font table {:?} out of range or overlapping",
                String::from_utf8_lossy(tag)
            ),
            Self::TooLarge => f.write_str("extracted face larger than input"),
        }
    }
}

impl std::error::Error for TtcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(e) => Some(e),
            Self::BadTable(_) | Self::TooLarge => None,
        }
    }
}

struct Table<'a> {
    tag: [u8; 4],
    check_sum: u32,
    data: &'a [u8],
}

const MALFORMED: TtcError = TtcError::Parse(FaceParsingError::MalformedFont);

/// 모음이 아니면(TTF/OTF) 번호 0 만 받고 입력을 그대로 돌려준다.
pub fn extract(bytes: &[u8], index: u32) -> Result<Vec<u8>, TtcError> {
    let face = RawFace::parse(bytes, index).map_err(TtcError::Parse)?;
    if fonts_in_collection(bytes).is_none() {
        return Ok(bytes.to_vec());
    }
    let dir_at = usize::try_from(index)
        .ok()
        .and_then(|i| be32(bytes, i.checked_mul(4)?.checked_add(12)?))
        .and_then(|at| usize::try_from(at).ok())
        .ok_or(MALFORMED)?;
    let version = be32(bytes, dir_at).ok_or(MALFORMED)?;
    let tables = tables(&face, bytes)?;
    rebuild(version, &tables, bytes.len())
}

/// 디렉터리 순서 그대로, 범위 밖·겹침은 거부(길이 0 테이블은 같은 자리에 있어도 된다).
fn tables<'a>(face: &RawFace<'a>, bytes: &'a [u8]) -> Result<Vec<Table<'a>>, TtcError> {
    let mut tables = Vec::with_capacity(usize::from(face.table_records.len()));
    let mut spans = Vec::with_capacity(tables.capacity());
    for r in face.table_records {
        let tag = r.tag.to_bytes();
        let start = usize::try_from(r.offset).ok();
        let end = start.zip(usize::try_from(r.length).ok());
        let (start, end) = end
            .and_then(|(s, n)| Some((s, s.checked_add(n)?)))
            .ok_or(TtcError::BadTable(tag))?;
        let data = bytes.get(start..end).ok_or(TtcError::BadTable(tag))?;
        spans.push((start, end, tag));
        tables.push(Table {
            tag,
            check_sum: r.check_sum,
            data,
        });
    }
    if tables.is_empty() {
        return Err(MALFORMED);
    }
    spans.sort_unstable();
    match spans.windows(2).find(|w| w[0].1 > w[1].0) {
        Some(w) => Err(TtcError::BadTable(w[1].2)),
        None => Ok(tables),
    }
}

/// 새 sfnt: 헤더 + 디렉터리, 테이블은 4바이트 정렬. 테이블 체크섬은 내용이 같아 그대로 두고
/// (head 는 checkSumAdjustment 를 0 으로 보고 계산한 값이라 역시 그대로) 파일 전체 조정값만 다시 계산.
fn rebuild(version: u32, tables: &[Table], max: usize) -> Result<Vec<u8>, TtcError> {
    let count = u16::try_from(tables.len()).map_err(|_| MALFORMED)?;
    let header = 12 + 16 * tables.len();
    let total = tables
        .iter()
        .try_fold(header, |acc, t| acc.checked_add(padded(t.data.len())?))
        .filter(|&n| n <= max)
        .ok_or(TtcError::TooLarge)?;
    u32::try_from(total).map_err(|_| TtcError::TooLarge)?;
    let selector = count.checked_ilog2().unwrap_or(0);
    let range = 16u16.wrapping_shl(selector);
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&version.to_be_bytes());
    for v in [
        count,
        range,
        selector as u16,
        count.wrapping_mul(16).wrapping_sub(range),
    ] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    let mut offset = header;
    let mut head = None;
    for t in tables {
        if &t.tag == b"head" && t.data.len() >= 12 {
            head = Some(offset + 8);
        }
        out.extend_from_slice(&t.tag);
        for v in [t.check_sum, offset as u32, t.data.len() as u32] {
            out.extend_from_slice(&v.to_be_bytes());
        }
        offset += padded(t.data.len()).ok_or(TtcError::TooLarge)?;
    }
    for t in tables {
        out.extend_from_slice(t.data);
        out.resize(padded(out.len()).ok_or(TtcError::TooLarge)?, 0);
    }
    if let Some(at) = head {
        set_checksum_adjustment(&mut out, at);
    }
    Ok(out)
}

/// head.checkSumAdjustment = 0xB1B0AFBA − (그 자리를 0 으로 본 파일 전체 u32 합). `at` 은 4바이트 정렬.
fn set_checksum_adjustment(out: &mut [u8], at: usize) {
    let sum = out
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|&(i, _)| i * 4 != at)
        .fold(0u32, |s, (_, c)| s.wrapping_add(u32::from_be_bytes(*c)));
    if let Some(slot) = out.get_mut(at..).and_then(|s| s.get_mut(..4)) {
        slot.copy_from_slice(&0xB1B0_AFBAu32.wrapping_sub(sum).to_be_bytes());
    }
}

fn padded(len: usize) -> Option<usize> {
    Some(len.checked_add(3)? & !3)
}

#[cfg(test)]
#[path = "ttc_face_tests.rs"]
mod tests;
