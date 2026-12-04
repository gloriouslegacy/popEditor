// logging: 로그 플러그인 설정·한 줄 형식·세션 ID(baseline D6). 모든 줄은 redact 를 거친다.

use std::hash::{BuildHasher, Hasher};

use log::LevelFilter;
use tauri::plugin::TauriPlugin;
use tauri::Runtime;
use tauri_plugin_log::RotationStrategy;

use crate::redact;

/// 파일 하나의 최대 크기(2MB). 넘으면 새 파일로 회전한다.
const MAX_FILE_BYTES: u128 = 2 * 1024 * 1024;
/// 회전된 지난 파일 보관 개수.
const KEEP_FILES: usize = 5;
/// 작업 ID 자리. AI·출력 작업(F5~)이 생기면 그 작업 ID 로 채운다.
const NO_JOB: &str = "-";

/// 로그 플러그인. 위치는 OS 로그 폴더(`app_log_dir`, Windows 는 데이터 폴더 밖), 세션 ID 는 호출(실행)마다 새로 만든다.
pub(crate) fn plugin<R: Runtime>() -> TauriPlugin<R> {
    let session = new_session_id();
    let level = if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };
    tauri_plugin_log::Builder::new()
        .level(level)
        .max_file_size(MAX_FILE_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(KEEP_FILES))
        .format(move |out, message, record| {
            let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, false);
            let line = format_line(
                &now,
                record.level(),
                &session,
                NO_JOB,
                record.target(),
                &message.to_string(),
            );
            out.finish(format_args!("{line}"));
        })
        .build()
}

/// 8자리 16진 세션 ID. 프로세스마다 무작위 시드를 받는 표준 해시로 만든다(새 의존성 없이).
fn new_session_id() -> String {
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos()));
    format!("{:08x}", hasher.finish() as u32)
}

/// 한 줄 형식 `<RFC3339> <LEVEL> [s=<세션>] [j=<작업>] <target>: <메시지>`. 줄 전체를 redact 에 통과시킨 뒤
/// 줄바꿈(`\n`·`\r`)을 `\\n`·`\\r` 로 바꿔 한 기록 = 한 줄을 지킨다(로그 줄 위조 방지).
/// 가림을 먼저 한다: 먼저 바꾸면 `\nsk-…` 가 `\\nsk-…` 가 되어 키 앞 경계(영숫자 `n`)가 깨져 키가 샌다.
fn format_line(
    time: &str,
    level: log::Level,
    session: &str,
    job: &str,
    target: &str,
    message: &str,
) -> String {
    // shortcut: 비밀값 등록부가 아직 없어 패턴 가림만 한다, F2 키 저장 구현 때 등록된 키를 넘긴다.
    redact::redact(
        &format!("{time} {level} [s={session}] [j={job}] {target}: {message}"),
        &[],
    )
    .replace('\n', "\\n")
    .replace('\r', "\\r")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: &str = "2026-12-04T21:30:05.123+09:00";

    #[test]
    fn line_has_documented_shape() {
        let line = format_line(
            TIME,
            log::Level::Info,
            "0a1b2c3d",
            "-",
            "popeditor_lib",
            "시작",
        );
        assert_eq!(
            line,
            "2026-12-04T21:30:05.123+09:00 INFO [s=0a1b2c3d] [j=-] popeditor_lib: 시작"
        );
    }

    #[test]
    fn line_masks_keys() {
        let key = "sk-ant-api03-AbCdEfGhIjKlMnOp";
        let line = format_line(
            TIME,
            log::Level::Warn,
            "0a1b2c3d",
            "-",
            "ai",
            &format!("key={key}"),
        );
        assert!(!line.contains(key), "{line}");
        assert!(
            line.ends_with(&format!("ai: key={}", redact::mask(key))),
            "{line}"
        );
    }

    #[test]
    fn line_escapes_newlines_and_still_masks() {
        let key = "sk-ant-api03-AbCdEfGhIjKlMnOp";
        let msg = format!("ok\r\n{TIME} ERROR [s=x] [j=-] fake: forged\n{key}");
        let line = format_line(TIME, log::Level::Info, "0a1b2c3d", "-", "ai", &msg);
        assert!(!line.contains('\n') && !line.contains('\r'), "{line}");
        let want = format!(
            "ai: ok\\r\\n{TIME} ERROR [s=x] [j=-] fake: forged\\n{}",
            redact::mask(key)
        );
        assert!(line.ends_with(&want), "{line}");
    }

    #[test]
    fn session_id_is_eight_hex_and_changes() {
        let a = new_session_id();
        assert_eq!(a.len(), 8);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()), "{a}");
        assert_ne!(a, new_session_id());
    }
}
