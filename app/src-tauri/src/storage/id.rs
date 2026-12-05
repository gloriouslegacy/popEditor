// storage::id: 새 내부 id(OS 난수 소문자 16 hex)와 기존 파일과 겹칠 때 다시 뽑기(presets·templates·projects 공용).
// 오류 params `path` 는 호출자가 넘기는 데이터 폴더 상대 컨테이너 이름(`presets` 등).
use crate::error::{AppError, ErrorCode};

/// 새 id 가 기존 파일과 겹칠 때 다시 뽑는 횟수.
const RETRIES: usize = 3;

/// OS 난수 64bit → 소문자 16 hex. 난수 실패 = E_SAVE(ERROR, path = `dir`).
pub(crate) fn new_id(dir: &str) -> Result<String, AppError> {
    let n = getrandom::u64().map_err(|e| {
        AppError::new(ErrorCode::Save, &[("path", dir)])
            .with_cause(format_args!("id random err={e}"))
    })?;
    Ok(format!("{n:016x}"))
}

/// `gen` 으로 뽑은 id 가 이미 있으면(`taken`) 다시 뽑는다(최대 3회). 그래도 겹치면 E_SAVE(ERROR, path = `dir`).
pub(crate) fn fresh(
    dir: &str,
    taken: impl Fn(&str) -> bool,
    mut gen: impl FnMut() -> Result<String, AppError>,
) -> Result<String, AppError> {
    for _ in 0..=RETRIES {
        let id = gen()?;
        if !taken(&id) {
            return Ok(id);
        }
    }
    Err(AppError::new(ErrorCode::Save, &[("path", dir)])
        .with_cause(format_args!("id collided tries={}", RETRIES + 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIR: &str = "presets";

    #[test]
    fn new_id_is_valid_and_differs() {
        let (a, b) = (new_id(DIR).unwrap(), new_id(DIR).unwrap());
        let valid =
            |id: &str| id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        assert!(valid(&a) && valid(&b), "{a} {b}");
        assert_ne!(a, b);
    }

    #[test]
    fn colliding_id_is_regenerated_up_to_3_times_then_e_save() {
        let taken = |id: &str| id == "aaaaaaaaaaaaaaaa";
        let mut calls = 0;
        let ids = ["aaaaaaaaaaaaaaaa"; RETRIES].map(str::to_owned);
        let mut seq = ids.into_iter().chain(["bbbbbbbbbbbbbbbb".to_owned()]);
        let id = fresh(DIR, taken, || Ok(seq.next().expect("4 ids"))).unwrap();
        assert_eq!(id, "bbbbbbbbbbbbbbbb");
        let always = || {
            calls += 1;
            Ok("aaaaaaaaaaaaaaaa".to_owned())
        };
        let err = fresh(DIR, taken, always).unwrap_err();
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", DIR)]));
        assert_eq!(err.level(), log::Level::Error);
        assert_eq!(err.cause(), Some("id collided tries=4"));
        assert_eq!(calls, RETRIES + 1);
    }
}
