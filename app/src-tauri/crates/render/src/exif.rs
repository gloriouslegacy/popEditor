//! JPEG EXIF 방향(0x0112) 읽기와 픽셀 회전·뒤집기, AI 사본에서 뺄 메타데이터 유무 훑기(F12, connect.md V-8).
//! 방향 입력은 디코더가 넘긴 `Exif\0\0` 뒤 TIFF 바이트다. 모든 오프셋을 경계 검사하고,
//! 읽을 수 없거나 값이 1~8 밖이면 방향 1(그대로)로 본다.

const ORIENTATION_TAG: u16 = 0x0112;
const TYPE_SHORT: u16 = 3;
const IFD_ENTRY_LEN: usize = 12;
/// 메타데이터를 실을 수 없는 청크만 허용한다. 그 밖(비공개·sPLT·eXIf·tEXt 등)은 모두 메타데이터로 본다.
const PNG_PLAIN_CHUNKS: [&[u8; 4]; 11] = [
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"pHYs", b"sBIT",
    b"bKGD",
];
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// 허용 목록 마커인지. APP0 은 썸네일 없는 표준 JFIF(본문 14), APP14 는 Adobe(본문 12)일 때만 허용한다.
fn jpeg_marker_is_plain(marker: u8, body: &[u8]) -> bool {
    match marker {
        0xC8 => false,
        0xC0..=0xCF | 0xDA..=0xDD => true,
        0xE0 => body.len() == 14 && body.starts_with(b"JFIF\0"),
        0xEE => body.len() == 12 && body.starts_with(b"Adobe"),
        _ => false,
    }
}

/// JPEG 에 메타데이터 마커가 있으면 true. 구조를 끝까지 읽지 못하거나 EOI 뒤에 바이트가 있어도 true.
pub(crate) fn jpeg_has_metadata(jpeg: &[u8]) -> bool {
    scan_jpeg(jpeg).unwrap_or(true)
}

/// PNG 에 메타데이터 청크가 있으면 true. 구조를 끝까지 읽지 못하거나 IEND 뒤에 바이트가 있어도 true.
pub(crate) fn png_has_metadata(png: &[u8]) -> bool {
    scan_png(png).unwrap_or(true)
}

/// None 은 구조가 이상하다는 뜻이다(호출부가 메타데이터 있음으로 본다).
fn scan_jpeg(jpeg: &[u8]) -> Option<bool> {
    if jpeg.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut at: usize = 2;
    loop {
        if *jpeg.get(at)? != 0xFF {
            return None;
        }
        let mut next = at.checked_add(1)?;
        while *jpeg.get(next)? == 0xFF {
            next = next.checked_add(1)?;
        }
        let marker = *jpeg.get(next)?;
        at = next.checked_add(1)?;
        match marker {
            0xD9 => return (at == jpeg.len()).then_some(false),
            0x01 | 0xD0..=0xD8 => return None,
            _ => {}
        }
        let len = usize::from(u16::from_be_bytes(
            jpeg.get(at..at.checked_add(2)?)?.try_into().ok()?,
        ));
        if len < 2 {
            return None;
        }
        let end = at.checked_add(len)?;
        if !jpeg_marker_is_plain(marker, jpeg.get(at.checked_add(2)?..end)?) {
            return Some(true);
        }
        at = end;
        if marker == 0xDA {
            at = skip_entropy(jpeg, at)?;
        }
    }
}

/// 엔트로피 부호 데이터를 건너뛰어 다음 마커의 0xFF 위치를 돌려준다(FF00·RST·채움 FF 는 데이터로 본다).
fn skip_entropy(jpeg: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let ff = at.checked_add(jpeg.get(at..)?.iter().position(|&b| b == 0xFF)?)?;
        let next = ff.checked_add(1)?;
        match *jpeg.get(next)? {
            0x00 | 0xD0..=0xD7 | 0xFF => at = next,
            _ => return Some(ff),
        }
    }
}

fn scan_png(png: &[u8]) -> Option<bool> {
    if png.get(..8)? != PNG_SIGNATURE {
        return None;
    }
    let mut at: usize = 8;
    loop {
        let head = png.get(at..at.checked_add(8)?)?;
        let len = u32::from_be_bytes(head[..4].try_into().ok()?);
        let kind = &head[4..];
        if len > 0x7FFF_FFFF || !kind.iter().all(u8::is_ascii_alphabetic) {
            return None;
        }
        if !PNG_PLAIN_CHUNKS.iter().any(|c| c.as_slice() == kind) {
            return Some(true);
        }
        at = at
            .checked_add(12)?
            .checked_add(usize::try_from(len).ok()?)?;
        if kind == b"IEND" {
            return (at == png.len()).then_some(false);
        }
    }
}

/// TIFF 바이트의 IFD0 에서 방향 값(1~8)을 읽는다.
pub(crate) fn orientation(tiff: &[u8]) -> u16 {
    read_orientation(tiff)
        .filter(|o| (1..=8).contains(o))
        .unwrap_or(1)
}

fn read_orientation(tiff: &[u8]) -> Option<u16> {
    let big = match tiff.get(..4)? {
        b"II*\0" => false,
        b"MM\0*" => true,
        _ => return None,
    };
    let bytes = |at: usize, n: usize| tiff.get(at..at.checked_add(n)?);
    let u16_at = |at: usize| {
        let b: [u8; 2] = bytes(at, 2)?.try_into().ok()?;
        Some(if big {
            u16::from_be_bytes(b)
        } else {
            u16::from_le_bytes(b)
        })
    };
    let u32_at = |at: usize| {
        let b: [u8; 4] = bytes(at, 4)?.try_into().ok()?;
        Some(if big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        })
    };
    let ifd = usize::try_from(u32_at(4)?).ok()?;
    for i in 0..usize::from(u16_at(ifd)?) {
        let entry = ifd.checked_add(2)?.checked_add(i * IFD_ENTRY_LEN)?;
        if u16_at(entry)? != ORIENTATION_TAG {
            continue;
        }
        if u16_at(entry.checked_add(2)?)? != TYPE_SHORT || u32_at(entry.checked_add(4)?)? != 1 {
            return None;
        }
        return u16_at(entry.checked_add(8)?);
    }
    None
}

/// 방향 값대로 픽셀을 돌리거나 뒤집어 (픽셀, 가로, 세로) 를 돌려준다. 5~8 은 가로·세로가 바뀐다.
pub(crate) fn orient(src: Vec<u8>, (w, h): (u32, u32), ch: usize, o: u16) -> (Vec<u8>, u32, u32) {
    if !(2..=8).contains(&o) {
        return (src, w, h);
    }
    let (w, h) = (w as usize, h as usize);
    let (ow, oh) = if o >= 5 { (h, w) } else { (w, h) };
    let mut out = Vec::with_capacity(src.len());
    for y in 0..oh {
        for x in 0..ow {
            let (sx, sy) = match o {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let at = (sy * w + sx) * ch;
            out.extend_from_slice(&src[at..at + ch]);
        }
    }
    (out, ow as u32, oh as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SOI · APP0(표준 JFIF, 길이 16) · SOS(길이 2) · 엔트로피(FF00·RST0 포함) · EOI
    const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0\0\x10JFIF\0\x01\x02\0\0\x01\0\x01\0\0\
        \xFF\xDA\0\x02\x01\xFF\0\xFF\xD0\x02\xFF\xD9";
    const APP0_END: usize = 20;

    fn png(chunks: &[(&[u8; 4], u32, usize)]) -> Vec<u8> {
        let mut out = PNG_SIGNATURE.to_vec();
        for &(kind, len, body) in chunks {
            out.extend(len.to_be_bytes());
            out.extend(kind);
            out.extend(vec![0; body + 4]);
        }
        out
    }

    #[test]
    fn jpeg_scan_finds_metadata_and_treats_odd_structure_as_metadata() {
        assert!(!jpeg_has_metadata(JPEG));
        let with = |at: usize, bytes: &[u8]| [&JPEG[..at], bytes, &JPEG[at..]].concat();
        let adobe = b"\xFF\xEE\0\x0EAdobe\0\x64\0\0\0\0\x01";
        assert!(!jpeg_has_metadata(&with(APP0_END, adobe)));
        assert!(!jpeg_has_metadata(&with(APP0_END, b"\xFF\xDD\0\x04\0\0")));
        for seg in [
            b"\xFF\xFE\0\x03x".as_slice(),
            b"\xFF\xE1\0\x02",
            b"\xFF\xE3\0\x03x",
            b"\xFF\xEF\0\x03x",
            b"\xFF\xC8\0\x02",
            b"\xFF\xEE\0\x0FAdobe\0\x64\0\0\0\0\x01x",
            b"\xFF\xE0\0\x10JFXX\0\x01\x02\0\0\x01\0\x01\0\0",
        ] {
            assert!(jpeg_has_metadata(&with(APP0_END, seg)), "{seg:?}");
        }
        assert!(jpeg_has_metadata(&with(JPEG.len(), &[0])));
        let mut odd = JPEG.to_vec();
        odd[5] = 1;
        assert!(jpeg_has_metadata(&odd));
        odd[5] = 0xF0;
        assert!(jpeg_has_metadata(&odd));
        assert!(jpeg_has_metadata(&JPEG[..JPEG.len() - 1]));
        assert!(jpeg_has_metadata(b"not a jpeg"));
    }

    #[test]
    fn png_scan_finds_metadata_and_treats_odd_structure_as_metadata() {
        let plain = png(&[(b"IHDR", 13, 13), (b"IDAT", 1, 1), (b"IEND", 0, 0)]);
        assert!(!png_has_metadata(&plain));
        let mut all_plain: Vec<_> = PNG_PLAIN_CHUNKS.iter().map(|&k| (k, 1, 1)).collect();
        all_plain.retain(|c| c.0 != b"IEND");
        all_plain.push((b"IEND", 0, 0));
        assert!(!png_has_metadata(&png(&all_plain)));
        for kind in [
            b"eXIf", b"tEXt", b"iCCP", b"tIME", b"sPLT", b"prVt", b"IDAt",
        ] {
            assert!(png_has_metadata(&png(&[(b"IHDR", 13, 13), (kind, 1, 1)])));
        }
        assert!(png_has_metadata(&png(&[(b"IHDR", 13, 13)])));
        assert!(png_has_metadata(&png(&[
            (b"IHDR", 99, 13),
            (b"IEND", 0, 0)
        ])));
        assert!(png_has_metadata(&png(&[(b"IHDR", u32::MAX, 13)])));
        assert!(png_has_metadata(&png(&[
            (b"IH\0R", 13, 13),
            (b"IEND", 0, 0)
        ])));
        assert!(png_has_metadata(&[plain.as_slice(), &[0]].concat()));
    }
}
