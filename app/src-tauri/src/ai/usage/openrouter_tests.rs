use super::*;
use crate::error::ErrorCode;
use serde_json::json;

const KEY: &str = "openrouter-usage-test-key-5c2e";

fn at(rfc3339: &str) -> DateTime<Utc> {
    rfc3339.parse().expect("time")
}

fn now() -> DateTime<Utc> {
    at("2026-12-14T15:30:00Z")
}

fn reply(used: Value, limit: Value) -> Vec<u8> {
    json!({ "data": { "label": KEY, "free_model_daily_requests": { "used": used, "limit": limit } } })
        .to_string()
        .into_bytes()
}

fn stored(id: &str) -> Result<Option<String>, AppError> {
    assert_eq!(id, "openrouter");
    Ok(Some(KEY.to_owned()))
}

fn unreadable(_: &str) -> Result<Option<String>, AppError> {
    Err(keystore_error())
}

fn keystore_error() -> AppError {
    AppError::new(ErrorCode::Keystore, &[])
}

/// 키를 읽었으면 상태는 묻지 않는다.
fn unasked(_: &str) -> Result<KeyState, AppError> {
    panic!("must not ask the key state")
}

/// 저장된 키로 요청해 `answer` 를 받은 조회.
fn answered(answer: Result<Vec<u8>, UsageFail>) -> Result<FreeUsage, Failure> {
    fetch_with(stored, unasked, |_| answer, now())
}

#[test]
fn t13_5_reads_todays_free_requests_with_the_stored_key() {
    let get = |auth: &[(&'static str, String)]| {
        assert_eq!(auth, [("Authorization", format!("Bearer {KEY}"))]);
        Ok(reply(json!(20), json!(50)))
    };
    let want = FreeUsage {
        window: UsageWindow {
            kind: WindowKind::FreeToday,
            used_percent: 40.0,
            resets_at: Some(at("2026-12-15T00:00:00Z")),
        },
        used: 20,
        limit: 50,
    };
    assert_eq!(fetch_with(stored, unasked, get, now()), Ok(want));
}

#[test]
fn t13_5_percent_is_clamped_but_counts_are_kept() {
    for (used, percent) in [(0, 0.0), (50, 100.0), (61, 100.0)] {
        let got = answered(Ok(reply(json!(used), json!(50)))).expect("usage");
        let shown = (got.window.used_percent, got.used, got.limit);
        assert_eq!(shown, (percent, used, 50));
    }
}

#[test]
fn t13_5_zero_limit_or_bad_counts_have_no_value() {
    let bodies = [
        reply(json!(0), json!(0)),
        reply(json!(3), json!(0)),
        reply(json!(3), json!(-1)),
        reply(json!(-3), json!(50)),
        reply(json!(1.5), json!(50)),
        reply(json!("20"), json!(50)),
        reply(json!(20), json!(null)),
        json!({ "data": { "usage_daily": 1 } })
            .to_string()
            .into_bytes(),
        b"[]".to_vec(),
        format!("{KEY} not json").into_bytes(),
    ];
    for body in bodies {
        let shown = String::from_utf8_lossy(&body).into_owned();
        assert_eq!(answered(Ok(body)), Err(Failure::Unreadable), "{shown}");
    }
}

#[test]
fn t13_5_missing_locked_and_broken_key_store_send_no_request() {
    type Load = fn(&str) -> Result<Option<String>, AppError>;
    type Status = fn(&str) -> Result<KeyState, AppError>;
    let cases: [(Load, Status, Failure); 4] = [
        (|_| Ok(None), unasked, Failure::KeyMissing),
        (unreadable, |_| Ok(KeyState::Locked), Failure::KeyLocked),
        (unreadable, |_| Ok(KeyState::Readable), Failure::KeyStore),
        (unreadable, |_| Err(keystore_error()), Failure::KeyStore),
    ];
    for (load, status, want) in cases {
        let no_request = |_: &[_]| panic!("must not send a request");
        assert_eq!(fetch_with(load, status, no_request, now()), Err(want));
    }
}

#[test]
fn reset_time_is_the_next_utc_midnight() {
    let body = reply(json!(1), json!(50));
    for (now, want) in [
        ("2026-12-14T00:00:00Z", "2026-12-15T00:00:00Z"),
        ("2026-12-31T23:59:59Z", "2027-01-01T00:00:00Z"),
        ("2026-12-15T08:00:00+09:00", "2026-12-15T00:00:00Z"),
    ] {
        let got = parse(&body, at(now)).expect("usage");
        assert_eq!(got.window.resets_at, Some(at(want)), "{now}");
    }
}

#[test]
fn request_failures_keep_only_the_kind() {
    let cause = format!("{KEY} https://openrouter.ai/");
    let cases = [
        (UsageFail::Refused, Failure::Unauthorized),
        (UsageFail::Limited(Some(90)), Failure::RateLimited(Some(90))),
        (UsageFail::Limited(None), Failure::RateLimited(None)),
        (UsageFail::Timeout, Failure::Timeout),
        (UsageFail::Cancelled, Failure::Cancelled),
        (UsageFail::TooLarge, Failure::TooLarge),
        (UsageFail::Connect { cause }, Failure::Network),
        (UsageFail::Status(302), Failure::Status(302)),
    ];
    for (fail, want) in cases {
        assert_eq!(answered(Err(fail)), Err(want));
    }
}
