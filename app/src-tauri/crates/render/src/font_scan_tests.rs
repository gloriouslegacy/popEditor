//! T20.2(순수 판정) — 내장 폰트 바이트와 그 사본을 조작해 시험한다(시스템 폰트 안 씀).

use super::*;
use crate::font_info::font_info;

macro_rules! builtin {
    ($file:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../resources/fonts/",
            $file
        ))
    };
}

const PRETENDARD: &[u8] = builtin!("Pretendard-Regular.otf");
const NOTO_BOLD: &[u8] = builtin!("NotoSansKR-Bold.otf");

fn scan_with(bytes: &[u8], max_faces: u32) -> Vec<Result<FaceSummary, Broken>> {
    scan_faces(bytes.len() as u64, max_faces, |offset, n| {
        let start = usize::try_from(offset).ok()?;
        bytes.get(start..start.checked_add(n)?).map(<[u8]>::to_vec)
    })
}

fn scan_one(bytes: &[u8]) -> FaceSummary {
    let faces = scan_with(bytes, 64);
    assert_eq!(faces.len(), 1);
    faces.into_iter().next().unwrap().unwrap()
}

fn be16(font: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([font[at], font[at + 1]])
}

fn be32(font: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]])
}

fn patch(font: &mut [u8], at: usize, value: u16) {
    font[at..at + 2].copy_from_slice(&value.to_be_bytes());
}

/// 테이블 디렉터리 레코드 시작 위치(단일 폰트).
fn record(font: &[u8], tag: &[u8; 4]) -> usize {
    (0..be16(font, 4) as usize)
        .map(|i| 12 + i * 16)
        .find(|&at| &font[at..at + 4] == tag)
        .unwrap()
}

fn table_offset(font: &[u8], tag: &[u8; 4]) -> usize {
    be32(font, record(font, tag) + 8) as usize
}

fn with_fs_type(os2_version: Option<u16>, fs_type: u16) -> FaceSummary {
    let mut bytes = PRETENDARD.to_vec();
    let os2 = table_offset(&bytes, b"OS/2");
    if let Some(version) = os2_version {
        patch(&mut bytes, os2, version);
    }
    patch(&mut bytes, os2 + 8, fs_type);
    scan_one(&bytes)
}

/// 두 폰트를 이어 붙인 모음(TTC) — 테이블 위치에 각 폰트 시작을 더한다.
fn collection(fonts: &[&[u8]], declared: u32) -> Vec<u8> {
    let mut out = b"ttcf".to_vec();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&declared.to_be_bytes());
    let mut base = 12 + 4 * fonts.len();
    let mut bodies = Vec::new();
    for font in fonts {
        out.extend_from_slice(&(base as u32).to_be_bytes());
        let mut body = font.to_vec();
        for i in 0..be16(font, 4) as usize {
            let at = 12 + i * 16 + 8;
            let moved = be32(font, at) + base as u32;
            body[at..at + 4].copy_from_slice(&moved.to_be_bytes());
        }
        base += body.len();
        bodies.extend_from_slice(&body);
    }
    out.extend_from_slice(&bodies);
    out
}

/// 내장 6종: font_info 와 같은 패밀리·굵기·기울임, 한글 지원, 가변 아님, 뺄 이유 없음.
#[test]
fn builtin_faces_match_font_info() {
    let fonts: [&[u8]; 6] = [
        PRETENDARD,
        builtin!("Pretendard-Medium.otf"),
        builtin!("Pretendard-Bold.otf"),
        builtin!("Pretendard-Black.otf"),
        builtin!("NotoSansKR-Regular.otf"),
        NOTO_BOLD,
    ];
    for bytes in fonts {
        let info = font_info(bytes).unwrap();
        let face = scan_one(bytes);
        assert_eq!(
            (face.index, &face.family, face.weight, face.italic),
            (0, &info.family, info.weight, info.italic)
        );
        assert!(face.hangul && !face.variable, "{}", face.family);
        assert_eq!(face.skip, None);
        assert_eq!(
            face.fs_type,
            Some(be16(bytes, table_offset(bytes, b"OS/2") + 8))
        );
    }
}

/// 헤더만 읽는다 — 읽는 양은 테이블당 상한 안, 합계는 파일보다 훨씬 작다.
#[test]
fn reads_headers_only() {
    for bytes in [PRETENDARD, NOTO_BOLD] {
        let mut total = 0usize;
        let faces = scan_faces(bytes.len() as u64, 64, |offset, n| {
            assert!(n <= MAX_TABLE_BYTES);
            total += n;
            let start = offset as usize;
            bytes.get(start..start + n).map(<[u8]>::to_vec)
        });
        assert!(faces[0].is_ok());
        assert!(total * 4 < bytes.len(), "read {total} of {}", bytes.len());
    }
}

#[test]
fn fs_type_bits_are_skip_reasons() {
    assert_eq!(with_fs_type(None, 0x0002).skip, Some(Skip::Restricted));
    assert_eq!(with_fs_type(None, 0x0200).skip, Some(Skip::BitmapOnly));
    let no_subset = with_fs_type(None, 0x0100);
    assert_eq!(no_subset.skip, Some(Skip::NoSubset));
    assert_eq!(no_subset.fs_type, Some(0x0100));
    assert_eq!(with_fs_type(None, 0x0008).skip, None);
}

/// OS/2 판 4 이상에서 bit 1~3 이 둘 이상이면 해석 불가 — font_info 처럼 뺀다.
#[test]
fn unreadable_fs_type_is_skipped() {
    let mixed = with_fs_type(Some(4), 0x0006);
    assert_eq!(mixed.skip, Some(Skip::FsTypeUnknown));
    assert_eq!(mixed.fs_type, Some(0x0006));

    let mut bytes = PRETENDARD.to_vec();
    let at = record(&bytes, b"OS/2");
    bytes[at..at + 4].copy_from_slice(b"OS/3");
    let no_os2 = scan_one(&bytes);
    assert_eq!((no_os2.fs_type, no_os2.weight), (None, 400));
    assert_eq!(no_os2.skip, Some(Skip::FsTypeUnknown));
}

/// fsSelection 기울임 bit 는 italic + Skip::Italic(fsType 이유가 먼저).
#[test]
fn italic_face_is_skipped() {
    let mut bytes = PRETENDARD.to_vec();
    let os2 = table_offset(&bytes, b"OS/2");
    let fs_selection = be16(&bytes, os2 + 62);
    patch(&mut bytes, os2 + 62, fs_selection | 1);
    let face = scan_one(&bytes);
    assert!(face.italic && font_info(&bytes).unwrap().italic);
    assert_eq!(face.skip, Some(Skip::Italic));

    patch(&mut bytes, os2 + 8, 0x0002);
    assert_eq!(scan_one(&bytes).skip, Some(Skip::Restricted));
}

/// post 기울임 각도만 있어도 font_info 처럼 기울임.
#[test]
fn post_italic_angle_counts_as_italic() {
    let mut bytes = PRETENDARD.to_vec();
    let post = table_offset(&bytes, b"post");
    patch(&mut bytes, post + 4, 0xFFF4);
    assert!(font_info(&bytes).unwrap().italic);
    assert_eq!(scan_one(&bytes).skip, Some(Skip::Italic));
}

/// 읽지 않는 테이블 꼬리표를 fvar 로 바꾸면 가변.
#[test]
fn fvar_tag_marks_variable() {
    let mut bytes = PRETENDARD.to_vec();
    let at = record(&bytes, b"GSUB");
    bytes[at..at + 4].copy_from_slice(b"fvar");
    let face = scan_one(&bytes);
    assert!(face.variable);
    assert_eq!(face.skip, None);
}

/// cmap 이 없으면 한글 미지원(손상 아님).
#[test]
fn missing_cmap_is_not_hangul() {
    let mut bytes = PRETENDARD.to_vec();
    let at = record(&bytes, b"cmap");
    bytes[at..at + 4].copy_from_slice(b"cmaq");
    assert!(!scan_one(&bytes).hangul);
}

#[test]
fn garbage_and_truncated_are_broken() {
    let broken = vec![Err(Broken { index: 0 })];
    assert_eq!(scan_with(b"", 64), broken);
    assert_eq!(scan_with(b"not a font at all", 64), broken);
    assert_eq!(scan_with(&PRETENDARD[..64], 64), broken);
    let directory_end = 12 + 16 * be16(PRETENDARD, 4) as usize;
    assert_eq!(scan_with(&PRETENDARD[..directory_end], 64), broken);
}

/// 읽기 함수가 실패하거나 짧게 주면 손상.
#[test]
fn failed_or_short_reads_are_broken() {
    let broken = vec![Err(Broken { index: 0 })];
    let len = PRETENDARD.len() as u64;
    assert_eq!(scan_faces(len, 64, |_, _| None), broken);
    let short = scan_faces(len, 64, |offset, n| {
        let start = offset as usize;
        PRETENDARD
            .get(start..start + n.saturating_sub(1))
            .map(<[u8]>::to_vec)
    });
    assert_eq!(short, broken);
}

/// 테이블 길이가 상한을 넘으면 읽지 않고 손상.
#[test]
fn oversized_table_is_broken_without_reading() {
    let mut bytes = PRETENDARD.to_vec();
    let at = record(&bytes, b"name") + 12;
    bytes[at..at + 4].copy_from_slice(&(MAX_TABLE_BYTES as u32 + 1).to_be_bytes());
    let faces = scan_faces(u64::MAX, 64, |offset, n| {
        assert!(n <= MAX_TABLE_BYTES);
        let start = offset as usize;
        bytes.get(start..start + n).map(<[u8]>::to_vec)
    });
    assert_eq!(faces, vec![Err(Broken { index: 0 })]);
}

/// 패밀리 이름(ID 1·16)이 없으면 font_info 의 NoFamily 처럼 손상.
#[test]
fn missing_family_name_is_broken() {
    let mut bytes = PRETENDARD.to_vec();
    let name = table_offset(&bytes, b"name");
    for i in 0..be16(&bytes, name + 2) as usize {
        let id_at = name + 6 + i * 12 + 6;
        if matches!(be16(&bytes, id_at), 1 | 16) {
            patch(&mut bytes, id_at, 0x0100);
        }
    }
    assert_eq!(scan_with(&bytes, 64), vec![Err(Broken { index: 0 })]);
}

/// 모음은 face 마다 한 줄, 개수 상한을 넘는 face 는 무시.
#[test]
fn collection_lists_each_face_up_to_limit() {
    let ttc = collection(&[PRETENDARD, NOTO_BOLD], 2);
    let faces: Vec<_> = scan_with(&ttc, 64)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let summary: Vec<_> = faces
        .iter()
        .map(|f| (f.index, f.family.as_str(), f.weight, f.hangul, f.skip))
        .collect();
    assert_eq!(
        summary,
        [
            (0, "Pretendard", 400, true, None),
            (1, "Noto Sans KR", 700, true, None)
        ]
    );
    let limited = scan_with(&ttc, 1);
    assert_eq!(limited.len(), 1);
    assert_eq!(limited[0].as_ref().unwrap().family, "Pretendard");
}

/// 모음 안 한 face 가 깨져도 나머지는 그대로, face 0개 모음은 손상.
#[test]
fn collection_broken_face_and_empty() {
    let mut ttc = collection(&[PRETENDARD, NOTO_BOLD], 2);
    let past_end = ttc.len() as u32;
    ttc[16..20].copy_from_slice(&past_end.to_be_bytes());
    let faces = scan_with(&ttc, 64);
    assert_eq!(faces[0].as_ref().unwrap().family, "Pretendard");
    assert_eq!(faces[1], Err(Broken { index: 1 }));

    let empty = collection(&[], 0);
    assert_eq!(scan_with(&empty, 64), vec![Err(Broken { index: 0 })]);
}
