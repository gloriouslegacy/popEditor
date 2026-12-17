// F27 오픈 소스 고지: 빌드 때 묶은 고지 파일을 돌려준다(s9 §4-2). 파일이 없으면 빌드 실패(메인 결정 M3).
use std::time::Instant;

use crate::error::{AppError, ErrorCode};

const FILE: &str = "THIRD-PARTY-NOTICES.txt";
const MIB: usize = 1 << 20;
static NOTICES: &[u8] = include_bytes!("../resources/notices/THIRD-PARTY-NOTICES.txt");

/// 고지 전문(영어 원문). 상한 초과는 E_FILE_SIZE, 빈 값·UTF-8 아님은 E_FILE_BROKEN.
#[tauri::command]
pub(crate) fn app_notices() -> Result<String, AppError> {
    let started = Instant::now();
    let result = check(NOTICES, popeditor_core::limits::get().notices_max_bytes);
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(text) => log::debug!(target: "notices", "read result=ok bytes={} ms={ms}", text.len()),
        Err(e) => {
            log::log!(target: "notices", e.level(), "read result=rejected {} ms={ms}", e.for_log())
        }
    }
    result
}

/// 묶인 파일이 깨진 것은 빌드 결함이라 사람 조치(`fault`, ERROR).
fn check(bytes: &[u8], max: usize) -> Result<String, AppError> {
    if bytes.len() > max {
        let limit = (max / MIB).to_string();
        return Err(
            AppError::new(ErrorCode::FileSize, &[("file", FILE), ("limit", &limit)])
                .with_cause(format_args!("bytes={} max={max}", bytes.len()))
                .fault(),
        );
    }
    let broken = |cause: String| {
        AppError::new(ErrorCode::FileBroken, &[("file", FILE)])
            .with_cause(cause)
            .fault()
    };
    if bytes.is_empty() {
        return Err(broken("empty".to_owned()));
    }
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|e| broken(format!("utf8 {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: usize = 4 * MIB;

    #[test]
    fn over_limit_is_file_size() {
        let bytes = vec![b'a'; MAX + 1];
        let want = AppError::new(ErrorCode::FileSize, &[("file", FILE), ("limit", "4")]);
        assert_eq!(check(&bytes, MAX), Err(want));
        assert_eq!(check(&bytes, MAX).unwrap_err().level(), log::Level::Error);
    }

    #[test]
    fn at_limit_passes() {
        assert_eq!(check(&vec![b'a'; MAX], MAX).map(|s| s.len()), Ok(MAX));
    }

    #[test]
    fn empty_or_not_utf8_is_file_broken() {
        let want = AppError::new(ErrorCode::FileBroken, &[("file", FILE)]);
        assert_eq!(check(b"", MAX), Err(want.clone()));
        assert_eq!(check(b"MIT \xff\xfe", MAX), Err(want));
    }

    #[test]
    fn bundled_file_fits_limit_and_reads() {
        let max = popeditor_core::limits::get().notices_max_bytes;
        assert!(NOTICES.len() <= max, "bundled={} max={max}", NOTICES.len());
        let text = check(NOTICES, max).expect("bundled notices must read");
        assert!(!text.is_empty());
        assert_eq!(app_notices(), Ok(text));
    }
}
