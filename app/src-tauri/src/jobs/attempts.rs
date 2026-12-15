// jobs attempts: 재요청 루프(spec F6·F7 공용, s5-structure 결정 4). 실행 → 실패 분류 → 형식 오류(해석 실패·
// BadEnvelope)만 WARN·취소 확인·retrying 뒤 같은 입력으로 1회 더, 두 번째는 E_BAD_RESPONSE. 시도마다 종단 `jobs:` 한 줄(D6-1).
use std::sync::atomic::Ordering;
use std::time::Instant;

use super::generate::{Failure, Progress, Run};
use super::Cause;
use crate::ai::conn::CONNS;
use crate::ai::run::{Cause as RunCause, RunInput};
use crate::ai::RunErrorKind;
use crate::error::{AppError, ErrorCode};

/// 첫 요청 + 형식 오류 재요청 1회(spec F6).
const ATTEMPTS: u32 = 2;
/// 형식 오류 때 DEBUG(ai_wire)로 남기는 응답 앞부분 상한(바이트).
const WIRE_LOG_MAX: usize = 2 * 1024;

/// 응답 해석. 성공 = (결과, 종단 줄 개수 칸, 나머지 칸), 형식 오류 = (단계, 사유 — 로그 전용, 응답 원문 없음).
pub(super) type Parsed<T> = Result<(T, String, String), (&'static str, String)>;

/// 시도 로그 한 줄(레벨·class·개수 칸·나머지 칸).
type Log<'a> = &'a dyn Fn(log::Level, &str, &str, &dyn std::fmt::Display);
/// 성공·형식 오류(재요청 대상, 로그 칸)·그 밖의 실패.
type Once<T> = Result<T, Result<String, Failure>>;

/// 시도마다 같은 입력과 로그 칸.
pub(super) struct Call<'a> {
    pub input: &'a RunInput,
    pub provider: &'static str,
    /// 실패 줄의 개수 칸(예 `designs=0/3`).
    pub zero: &'a str,
}

/// 실행하고 `parse` 로 해석한다. 결과·실패 모두 여기서 로그를 남긴다(호출부는 다시 남기지 않는다).
/// 재요청 앞에서도 취소 플래그(`input.cancel`)를 본다.
pub(super) fn attempts<T>(
    call: &Call,
    run: &dyn Run,
    notify: &mut dyn FnMut(Progress),
    parse: &dyn Fn(&str) -> Parsed<T>,
) -> Result<T, Failure> {
    flow_attempts("", call, run, notify, parse)
}

/// `attempts` 와 같고 시도 줄 맨 앞에 `flow` 칸(예 `"edit "`)을 붙인다. 생성은 빈 칸이라 줄이 그대로다.
pub(super) fn flow_attempts<T>(
    flow: &str,
    call: &Call,
    run: &dyn Run,
    notify: &mut dyn FnMut(Progress),
    parse: &dyn Fn(&str) -> Parsed<T>,
) -> Result<T, Failure> {
    let (provider, zero) = (call.provider, call.zero);
    let mut attempt = 1;
    loop {
        let start = Instant::now();
        let log = |level: log::Level, class: &str, tally: &str, rest: &dyn std::fmt::Display| {
            log::log!(target: "jobs", level, "{flow}provider={provider} attempt={attempt} class={class} ms={} {tally} {rest}", start.elapsed().as_millis());
        };
        let wire = match once(call, run, parse, &log) {
            Ok(done) => return Ok(done),
            Err(Err(failure)) => return Err(failure),
            Err(Ok(wire)) => wire,
        };
        if attempt == ATTEMPTS {
            // params 는 문구 키만(F14): `{provider}` 는 연결 이름 키, 화면이 문구로 바꾼다.
            let conn = CONNS.iter().find(|c| c.id == provider);
            let label = conn.map_or(provider, |c| c.label_key);
            let error = AppError::new(ErrorCode::BadResponse, &[("provider", label)]);
            log(error.level(), "E_BAD_RESPONSE", zero, &wire);
            let error = error.with_cause(wire);
            return Err(Failure::Failed(provider, Cause::BadResponse, error));
        }
        log(log::Level::Warn, "E_BAD_RESPONSE", zero, &wire);
        if call.input.cancel.load(Ordering::SeqCst) {
            let error = AppError::new(ErrorCode::Cancelled, &[]);
            log(error.level(), "E_CANCELLED", zero, &"before retry");
            return Err(Failure::Failed(provider, Cause::Cancelled, error));
        }
        notify(Progress::Retrying);
        attempt += 1;
    }
}

/// 실행 한 번과 해석. 형식 오류는 `Err(Ok(로그 칸))` 으로 돌려 재요청을 맡기고, 그 밖의 실패는 여기서 남긴다.
fn once<T>(call: &Call, run: &dyn Run, parse: &dyn Fn(&str) -> Parsed<T>, log: Log) -> Once<T> {
    let ((stage, reason), bytes) = match run(call.input) {
        Ok(payload) => match parse(&payload) {
            Ok((done, tally, rest)) => {
                log(log::Level::Info, "ok", &tally, &rest);
                return Ok(done);
            }
            Err(bad) => {
                let head = &payload[..payload.floor_char_boundary(WIRE_LOG_MAX)];
                log::debug!(target: "ai_wire", "provider={} response={head:?}", call.provider);
                (bad, payload.len())
            }
        },
        Err(e) if e.cause == RunCause::Cli(RunErrorKind::BadEnvelope) => {
            (("envelope", e.why.unwrap_or_default()), 0)
        }
        Err(e) => {
            let class = e.cause.code().as_str();
            let error = e.app_error().with_cause(e.why.as_deref().unwrap_or("-"));
            log(error.level(), class, call.zero, &error.for_log());
            // NoProvider(모르는 id)는 실행 전 판정과 같은 거부로 둔다.
            return Err(Err(match Cause::from_run(&e.cause) {
                Some(cause) => Failure::Failed(call.provider, cause, error),
                None => Failure::Refused(error),
            }));
        }
    };
    Err(Ok(format!("stage={stage} reason={reason:?} bytes={bytes}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::model;
    use crate::ai::run::{RunError, DEADLINE};
    use std::cell::Cell;
    use std::sync::{atomic::AtomicBool, Arc};

    fn input() -> RunInput {
        RunInput {
            provider: "claude".into(),
            stdin: String::new(),
            schema: String::new(),
            attachments: Vec::new(),
            choice: model::normalize("claude", None, None),
            deadline: DEADLINE,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 대역 실행: 차례대로 `replies` 를 돌려준다. `cancel_on_first` 면 첫 실행 중 취소 플래그를 세운다.
    fn go(
        replies: &[&str],
        cancel_on_first: bool,
    ) -> (Result<usize, Failure>, Vec<Progress>, usize) {
        let input = input();
        let call = Call {
            input: &input,
            provider: "claude",
            zero: "designs=0/1",
        };
        let calls = Cell::new(0);
        let run = |i: &RunInput| -> Result<String, RunError> {
            calls.set(calls.get() + 1);
            if cancel_on_first {
                i.cancel.store(true, Ordering::SeqCst);
            }
            Ok(replies[calls.get() - 1].to_owned())
        };
        let parse = |p: &str| -> Parsed<usize> {
            match p {
                "good" => Ok((p.len(), "designs=1/1".into(), "-".into())),
                _ => Err(("parse", "not json".into())),
            }
        };
        let mut events = Vec::new();
        let result = attempts(&call, &run, &mut |e| events.push(e), &parse);
        (result, events, calls.get())
    }

    fn failed(cause: Cause, code: ErrorCode, params: &[(&str, &str)]) -> Failure {
        Failure::Failed("claude", cause, AppError::new(code, params))
    }

    #[test]
    fn one_bad_format_then_success() {
        let (result, events, calls) = go(&["잡음", "good"], false);
        assert_eq!(result.ok(), Some(4));
        assert_eq!((events, calls), (vec![Progress::Retrying], 2));
    }

    #[test]
    fn two_bad_formats_are_bad_response() {
        let (result, events, calls) = go(&["잡음", ""], false);
        let want = failed(
            Cause::BadResponse,
            ErrorCode::BadResponse,
            &[("provider", "L_CONN_CLAUDE")],
        );
        assert_eq!(result.err(), Some(want));
        assert_eq!((events, calls), (vec![Progress::Retrying], 2));
    }

    #[test]
    fn cancel_before_retry_is_cancelled() {
        let (result, events, calls) = go(&["잡음", "good"], true);
        let want = failed(Cause::Cancelled, ErrorCode::Cancelled, &[]);
        assert_eq!(result.err(), Some(want));
        assert_eq!((events, calls), (vec![], 1));
    }
}
