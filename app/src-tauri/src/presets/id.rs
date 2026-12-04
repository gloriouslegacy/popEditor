// presets::id: 새 프리셋 id(OS 난수 소문자 16 hex)와 기존 파일과 겹칠 때 다시 뽑기.
use super::store::DIR;
use crate::error::{AppError, ErrorCode};

/// 새 id 가 기존 파일과 겹칠 때 다시 뽑는 횟수.
const RETRIES: usize = 3;

/// OS 난수 64bit → 소문자 16 hex. 난수 실패 = E_SAVE(ERROR).
pub(super) fn new_id() -> Result<String, AppError> {
    let n = getrandom::u64().map_err(|e| {
        log::error!(target: "presets", "id random failed err={e}");
        AppError::new(ErrorCode::Save, &[("path", DIR)])
    })?;
    Ok(format!("{n:016x}"))
}

/// `gen` 으로 뽑은 id 가 이미 있으면(`taken`) 다시 뽑는다(최대 3회). 그래도 겹치면 E_SAVE(ERROR).
pub(super) fn fresh(
    taken: impl Fn(&str) -> bool,
    mut gen: impl FnMut() -> Result<String, AppError>,
) -> Result<String, AppError> {
    for _ in 0..=RETRIES {
        let id = gen()?;
        if !taken(&id) {
            return Ok(id);
        }
    }
    log::error!(target: "presets", "new id collided with existing files tries={}", RETRIES + 1);
    Err(AppError::new(ErrorCode::Save, &[("path", DIR)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::store::is_valid_id;

    #[test]
    fn new_id_is_valid_and_differs() {
        let (a, b) = (new_id().unwrap(), new_id().unwrap());
        assert!(is_valid_id(&a) && is_valid_id(&b), "{a} {b}");
        assert_ne!(a, b);
    }

    #[test]
    fn colliding_id_is_regenerated_up_to_3_times_then_e_save() {
        let taken = |id: &str| id == "aaaaaaaaaaaaaaaa";
        let mut calls = 0;
        let ids = ["aaaaaaaaaaaaaaaa"; RETRIES].map(str::to_owned);
        let mut seq = ids.into_iter().chain(["bbbbbbbbbbbbbbbb".to_owned()]);
        let id = fresh(taken, || Ok(seq.next().expect("4 ids"))).unwrap();
        assert_eq!(id, "bbbbbbbbbbbbbbbb");
        let always = || {
            calls += 1;
            Ok("aaaaaaaaaaaaaaaa".to_owned())
        };
        let err = fresh(taken, always).unwrap_err();
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", DIR)]));
        assert_eq!(calls, RETRIES + 1);
    }
}
