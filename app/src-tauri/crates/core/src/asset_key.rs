//! 자산 키 형식 — design-format.md F4. 해시 계산·파일 쓰기는 storage 몫.

/// SHA-256 소문자 hex 길이.
const HASH_HEX_LEN: usize = 64;

/// 허용 확장자(JPEG 는 jpg 로 통일).
const EXTENSIONS: &[&str] = &["png", "jpg", "svg", "ttf", "otf"];

/// `<SHA-256 소문자 64hex>.<ext>` 형식이면 true. 경로 구분자·대문자·다른 확장자는 거부.
pub fn is_valid(key: &str) -> bool {
    key.split_once('.').is_some_and(|(hash, ext)| {
        hash.len() == HASH_HEX_LEN
            && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && EXTENSIONS.contains(&ext)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash() -> String {
        "0123456789abcdef".repeat(HASH_HEX_LEN / 16)
    }

    #[test]
    fn accepts_every_allowed_extension() {
        for ext in EXTENSIONS {
            assert!(is_valid(&format!("{}.{ext}", hash())), "{ext}");
        }
    }

    #[test]
    fn rejects_malformed_keys() {
        let h = hash();
        let bad = [
            String::new(),
            h.clone(),
            format!("{h}."),
            format!("{h}.jpeg"),
            format!("{h}.PNG"),
            format!("{h}.png.png"),
            format!("{}.png", h.to_uppercase()),
            format!("{}.png", &h[1..]),
            format!("{h}0.png"),
            format!("{}g.png", &h[1..]),
            format!("../{}.png", &h[3..]),
            format!("{}/.png", &h[1..]),
        ];
        for key in bad {
            assert!(!is_valid(&key), "{key}");
        }
    }
}
