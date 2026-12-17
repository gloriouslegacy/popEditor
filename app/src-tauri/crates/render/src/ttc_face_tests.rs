//! T20.1(TTC 부분) — 내장 폰트 둘로 만든 모음에서 face 를 떼어 font_info·layout·pdf 로 확인한다.

use super::*;
use crate::pdf::{self, PdfFont};
use crate::{font_info, layout, scene, Align, FontKey, FontSet, TextInput};
use pdf_extract::{Document, Object};
use std::collections::HashMap;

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
const TEXT: &str = "봄 시즌 세일";

fn be16(font: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([font[at], font[at + 1]]))
}

fn be32(font: &[u8], at: usize) -> usize {
    u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]) as usize
}

fn put32(font: &mut [u8], at: usize, value: usize) {
    font[at..at + 4].copy_from_slice(&(value as u32).to_be_bytes());
}

/// `dir` 에서 시작하는 테이블 디렉터리의 (꼬리표, 시작, 길이, 레코드 위치).
fn records(font: &[u8], dir: usize) -> Vec<([u8; 4], usize, usize, usize)> {
    (0..be16(font, dir + 4))
        .map(|i| dir + 12 + i * 16)
        .map(|at| {
            let tag = font[at..at + 4].try_into().unwrap();
            (tag, be32(font, at + 8), be32(font, at + 12), at)
        })
        .collect()
}

fn table<'a>(font: &'a [u8], dir: usize, tag: &[u8; 4]) -> &'a [u8] {
    let (_, start, len, _) = records(font, dir)
        .into_iter()
        .find(|r| &r.0 == tag)
        .unwrap();
    &font[start..start + len]
}

/// 폰트들을 이어 붙인 모음(TTC) — 테이블 위치에 각 폰트 시작을 더한다(font_scan_tests 와 같은 꼴).
fn collection(fonts: &[&[u8]]) -> Vec<u8> {
    let mut out = b"ttcf".to_vec();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&(fonts.len() as u32).to_be_bytes());
    let mut base = 12 + 4 * fonts.len();
    let mut bodies = Vec::new();
    for font in fonts {
        out.extend_from_slice(&(base as u32).to_be_bytes());
        let mut body = font.to_vec();
        for (_, start, _, at) in records(font, 0) {
            put32(&mut body, at + 8, start + base);
        }
        base += body.len();
        bodies.extend_from_slice(&body);
    }
    out.extend_from_slice(&bodies);
    out
}

fn face_dir(ttc: &[u8], index: usize) -> usize {
    be32(ttc, 12 + 4 * index)
}

fn key() -> FontKey {
    FontKey {
        family: "Noto Sans KR".to_owned(),
        weight: 700,
    }
}

fn shape(bytes: &[u8]) -> crate::TextLayout {
    let mut set = FontSet::default();
    set.insert("Noto Sans KR", 700, bytes);
    let input = TextInput {
        content: TEXT.to_owned(),
        family: "Noto Sans KR".to_owned(),
        weight: 700,
        size: 96.0,
        line_height: 1.25,
        width: 1000.0,
        align: Align::Left,
    };
    layout(&input, &set).unwrap()
}

/// 글자 요소 하나만 있는 시안 → 장면 → PDF.
fn pdf_of(bytes: &[u8]) -> Vec<u8> {
    let design = format!(
        r##"{{"v":1,"canvas":{{"w":1080,"h":400,"background":"#FFFFFF"}},"elements":[
        {{"id":"a1b2c3d4","kind":"text","role":"title","x":40,"y":100,"w":1000,"h":120,
        "rotation":0.0,"text":"{TEXT}","font":{{"family":"Noto Sans KR","weight":700}},
        "size":96,"color":"#111111","align":"left","lineHeight":1.25}}]}}"##
    );
    let design: popeditor_core::Design = serde_json::from_str(&design).unwrap();
    let layouts = HashMap::from([("a1b2c3d4".to_owned(), shape(bytes))]);
    let s = scene::build(&design, &layouts).unwrap();
    let fonts = [PdfFont {
        key: key(),
        bytes,
        embeddable: true,
    }];
    let out = pdf::write(&s, &fonts, &HashMap::new(), (s.width, s.height), 72, 5080).unwrap();
    assert!(out.outlined.is_empty());
    out.bytes
}

fn font_names(pdf: &[u8]) -> Vec<String> {
    let doc = Document::load_mem(pdf).unwrap();
    doc.objects
        .values()
        .filter_map(|o| match o {
            Object::Dictionary(d) => Some(d),
            Object::Stream(s) => Some(&s.dict),
            _ => None,
        })
        .filter_map(|d| d.get(b"FontName").and_then(|n| n.as_name()).ok())
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .collect()
}

#[test]
fn t20_1_ttc_face_extracts_family_weight_layout_and_pdf() {
    let ttc = collection(&[PRETENDARD, NOTO_BOLD]);
    let face = extract(&ttc, 1).unwrap();
    let info = font_info(&face).unwrap();
    assert_eq!((info.family.as_str(), info.weight), ("Noto Sans KR", 700));
    assert_eq!(
        font_info(&extract(&ttc, 0).unwrap()).unwrap().family,
        "Pretendard"
    );

    // 원본 단일 폰트와 같은 글리프로 셰이핑되고 대체 글꼴이 없다.
    let shaped = shape(&face);
    assert!(!shaped.fallback);
    let glyphs = |l: &crate::TextLayout| -> Vec<(FontKey, u32)> {
        let runs = l.lines.iter().flat_map(|line| &line.runs);
        runs.flat_map(|r| r.glyphs.iter().map(|g| (r.font.clone(), g.id)))
            .collect()
    };
    assert_eq!(glyphs(&shaped), glyphs(&shape(NOTO_BOLD)));

    let out = pdf_of(&face);
    let text = pdf_extract::extract_text_from_mem(&out).unwrap();
    assert!(text.contains(TEXT), "{text:?}");
    let names = font_names(&out);
    assert!(
        names.iter().any(|n| n.ends_with("+NotoSansKR-Bold")),
        "{names:?}"
    );
}

/// 떼어 낸 바이트: 테이블 내용은 원본과 같고(head 조정값 제외) 4바이트 정렬, 파일 체크섬이 맞고 입력보다 작다.
#[test]
fn extracted_tables_match_source_and_checksum() {
    let ttc = collection(&[PRETENDARD, NOTO_BOLD]);
    for (index, source) in [PRETENDARD, NOTO_BOLD].into_iter().enumerate() {
        let face = extract(&ttc, index as u32).unwrap();
        assert!(face.len() <= ttc.len() && face.len().is_multiple_of(4));
        assert_eq!(face[..4], source[..4]);
        let recs = records(&face, 0);
        assert_eq!(recs.len(), be16(source, 4));
        for (tag, start, len, _) in recs {
            assert!(start.is_multiple_of(4));
            let (got, want) = (&face[start..start + len], table(source, 0, &tag));
            if &tag == b"head" {
                assert_eq!((&got[..8], &got[12..]), (&want[..8], &want[12..]));
            } else {
                assert_eq!(got, want, "{}", String::from_utf8_lossy(&tag));
            }
        }
        let sum = face
            .chunks(4)
            .fold(0u32, |s, c| s.wrapping_add(be32(c, 0) as u32));
        assert_eq!(sum, 0xB1B0_AFBA);
    }
}

/// 다른 face 와 공유한 테이블(여기서는 0번의 post)도 복사된다.
#[test]
fn shared_table_is_copied() {
    let mut ttc = collection(&[PRETENDARD, NOTO_BOLD]);
    let (_, start, len, _) = records(&ttc, face_dir(&ttc, 0))
        .into_iter()
        .find(|r| &r.0 == b"post")
        .unwrap();
    let dir1 = face_dir(&ttc, 1);
    let (_, _, _, at) = records(&ttc, dir1)
        .into_iter()
        .find(|r| &r.0 == b"post")
        .unwrap();
    put32(&mut ttc, at + 8, start);
    put32(&mut ttc, at + 12, len);
    let face = extract(&ttc, 1).unwrap();
    assert_eq!(table(&face, 0, b"post"), table(PRETENDARD, 0, b"post"));
    assert_eq!(font_info(&face).unwrap().family, "Noto Sans KR");
}

/// TTF/OTF 는 번호 0 이면 그대로, 그 밖 번호는 범위 밖.
#[test]
fn single_font_is_returned_as_is() {
    assert_eq!(extract(PRETENDARD, 0).unwrap(), PRETENDARD);
    let out_of_range = TtcError::Parse(FaceParsingError::FaceIndexOutOfBounds);
    assert_eq!(extract(PRETENDARD, 1), Err(out_of_range));
}

#[test]
fn index_out_of_range_is_error() {
    let ttc = collection(&[PRETENDARD, NOTO_BOLD]);
    let out_of_range = Err(TtcError::Parse(FaceParsingError::FaceIndexOutOfBounds));
    assert_eq!(extract(&ttc, 2), out_of_range);
    assert_eq!(extract(&ttc, u32::MAX), out_of_range);
}

#[test]
fn garbage_and_truncated_are_errors() {
    let ttc = collection(&[PRETENDARD, NOTO_BOLD]);
    for bad in [&b""[..], b"not a font at all", &ttc[..14], &ttc[..30]] {
        assert!(
            matches!(extract(bad, 0), Err(TtcError::Parse(_))),
            "{bad:?}"
        );
    }
    // 1번 face 의 테이블 디렉터리 도중에서 자름 → 헤더 손상, 테이블 도중에서 자름 → 범위 밖.
    let dir1 = face_dir(&ttc, 1);
    assert!(matches!(
        extract(&ttc[..dir1 + 20], 1),
        Err(TtcError::Parse(_))
    ));
    assert!(matches!(
        extract(&ttc[..ttc.len() - 4], 1),
        Err(TtcError::BadTable(_))
    ));
}

#[test]
fn table_out_of_range_is_error() {
    let ttc = collection(&[PRETENDARD, NOTO_BOLD]);
    let (_, start, _, at) = records(&ttc, face_dir(&ttc, 1))[0];
    let tag: [u8; 4] = ttc[at..at + 4].try_into().unwrap();
    let mut long = ttc.clone();
    put32(&mut long, at + 12, ttc.len() - start + 1);
    assert_eq!(extract(&long, 1), Err(TtcError::BadTable(tag)));
    let mut far = ttc.clone();
    put32(&mut far, at + 8, u32::MAX as usize);
    assert_eq!(extract(&far, 1), Err(TtcError::BadTable(tag)));
}

/// 한 face 안 두 테이블이 겹치면 거부, 길이 0 테이블은 다른 테이블 시작과 같은 자리여도 된다.
#[test]
fn overlapping_tables_are_error() {
    let ttc = collection(&[PRETENDARD, NOTO_BOLD]);
    let recs = records(&ttc, face_dir(&ttc, 1));
    let (_, first_start, _, _) = recs[0];
    let (_, _, _, second) = recs[1];
    let mut overlap = ttc.clone();
    put32(&mut overlap, second + 8, first_start + 1);
    assert!(matches!(extract(&overlap, 1), Err(TtcError::BadTable(_))));
    let mut empty = ttc.clone();
    put32(&mut empty, second + 8, first_start);
    put32(&mut empty, second + 12, 0);
    assert!(extract(&empty, 1).is_ok());
}

/// 테이블 0개 face 는 손상.
#[test]
fn face_without_tables_is_error() {
    let mut ttc = collection(&[PRETENDARD, NOTO_BOLD]);
    let dir1 = face_dir(&ttc, 1);
    ttc[dir1 + 4..dir1 + 6].copy_from_slice(&0u16.to_be_bytes());
    let malformed = Err(TtcError::Parse(FaceParsingError::MalformedFont));
    assert_eq!(extract(&ttc, 1), malformed);
}

/// 1바이트 테이블 여섯 개를 빈틈없이 담은 모음 — 4바이트 정렬로 채우면 입력보다 커져 거부.
#[test]
fn output_larger_than_input_is_rejected() {
    let count = 6;
    let dir = 16;
    let data = dir + 12 + 16 * count;
    let mut ttc = b"ttcf".to_vec();
    ttc.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    ttc.extend_from_slice(&1u32.to_be_bytes());
    ttc.extend_from_slice(&(dir as u32).to_be_bytes());
    ttc.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    ttc.extend_from_slice(&(count as u16).to_be_bytes());
    ttc.extend_from_slice(&[0; 6]);
    for i in 0..count {
        ttc.extend_from_slice(&[b't', b'a', b'b', b'0' + i as u8]);
        for v in [0, data + i, 1] {
            ttc.extend_from_slice(&(v as u32).to_be_bytes());
        }
    }
    ttc.extend_from_slice(&[0; 6]);
    assert_eq!(ttc.len(), data + count);
    assert_eq!(extract(&ttc, 0), Err(TtcError::TooLarge));
}
