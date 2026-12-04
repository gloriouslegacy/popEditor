// claude: `auth status --json` 의 loggedIn·loginExpiresAt·subscriptionType 으로 판별(ai-cli.md 실측).
use chrono::{DateTime, Utc};
use serde_json::Value;

use super::provider::{CliOutput, Login, Plan, Provider, ProviderSpec};

pub(super) struct Claude;

impl Provider for Claude {
    fn spec(&self) -> &'static ProviderSpec {
        &super::CLAUDE
    }

    fn status_args(&self) -> &'static [&'static str] {
        &["auth", "status", "--json"]
    }

    fn parse_status(&self, out: &CliOutput, now: DateTime<Utc>) -> (Login, Plan) {
        if out.code.is_none() || out.too_large() {
            return (Login::CheckFailed, Plan::Unknown);
        }
        let Ok(json) = serde_json::from_str::<Value>(&out.stdout) else {
            return (Login::CheckFailed, Plan::Unknown);
        };
        let Some(logged_in) = json.get("loggedIn").and_then(Value::as_bool) else {
            return (Login::CheckFailed, Plan::Unknown);
        };
        // loggedIn:true 인데 실패 종료면 판단을 믿지 않는다.
        if logged_in && out.code != Some(0) {
            return (Login::CheckFailed, Plan::Unknown);
        }
        match login(&json, logged_in, now) {
            Login::CheckFailed => (Login::CheckFailed, Plan::Unknown),
            l => (l, plan(&json)),
        }
    }
}

// loginExpiresAt 이 없거나 null 이면(API 키 방식) 만료 없음, 있는데 RFC3339 문자열이 아니면 CheckFailed.
fn login(json: &Value, logged_in: bool, now: DateTime<Utc>) -> Login {
    if !logged_in {
        return Login::LoggedOut;
    }
    let expires = match json.get("loginExpiresAt") {
        None | Some(Value::Null) => return Login::LoggedIn,
        Some(v) => v
            .as_str()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok()),
    };
    match expires {
        None => Login::CheckFailed,
        Some(at) if at < now => Login::Expired,
        Some(_) => Login::LoggedIn,
    }
}

// API 키 방식은 subscriptionType 이 없어 Unknown 이 된다.
fn plan(json: &Value) -> Plan {
    match json.get("subscriptionType").and_then(Value::as_str) {
        Some("pro" | "max" | "team" | "enterprise") => Plan::Paid,
        Some("free") => Plan::Free,
        _ => Plan::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 실측 필드 모양을 본뜬 고정본(이메일·조직은 가짜 값).
    const LOGGED_IN: &str = r#"{"loggedIn":true,"authMethod":"claude.ai","email":"user@example.com","orgName":"Example Org","subscriptionType":"max","planTier":"max_5x","loginExpiresAt":"2026-12-06T09:00:00.000Z"}"#;

    fn parse_at(code: Option<i32>, stdout: &str, now: &str) -> (Login, Plan) {
        let now = DateTime::parse_from_rfc3339(now).unwrap().to_utc();
        Claude.parse_status(&CliOutput::new(code, stdout, ""), now)
    }

    fn parse(code: Option<i32>, stdout: &str) -> (Login, Plan) {
        parse_at(code, stdout, "2026-12-05T12:00:00Z")
    }

    #[test]
    fn logged_in_before_expiry_is_paid() {
        assert_eq!(parse(Some(0), LOGGED_IN), (Login::LoggedIn, Plan::Paid));
    }

    #[test]
    fn past_expiry_is_expired() {
        let r = parse_at(Some(0), LOGGED_IN, "2026-12-06T09:00:01Z");
        assert_eq!(r, (Login::Expired, Plan::Paid));
    }

    #[test]
    fn logged_out() {
        let r = parse(Some(1), r#"{"loggedIn":false}"#);
        assert_eq!(r, (Login::LoggedOut, Plan::Unknown));
    }

    #[test]
    fn broken_json_or_missing_field_is_check_failed() {
        let failed = (Login::CheckFailed, Plan::Unknown);
        assert_eq!(parse(Some(0), r#"{"loggedIn":tr"#), failed);
        assert_eq!(parse(Some(0), r#"{"authMethod":"claude.ai"}"#), failed);
        assert_eq!(parse(None, LOGGED_IN), failed);
    }

    #[test]
    fn logged_in_with_failed_exit_is_check_failed() {
        let failed = (Login::CheckFailed, Plan::Unknown);
        assert_eq!(parse(Some(1), LOGGED_IN), failed);
    }

    #[test]
    fn null_expiry_is_logged_in() {
        let json = r#"{"loggedIn":true,"loginExpiresAt":null}"#;
        assert_eq!(parse(Some(0), json), (Login::LoggedIn, Plan::Unknown));
    }

    #[test]
    fn non_string_or_bad_expiry_is_check_failed() {
        let failed = (Login::CheckFailed, Plan::Unknown);
        let number = r#"{"loggedIn":true,"subscriptionType":"max","loginExpiresAt":123}"#;
        let bad = r#"{"loggedIn":true,"subscriptionType":"max","loginExpiresAt":"tomorrow"}"#;
        assert_eq!(parse(Some(0), number), failed);
        assert_eq!(parse(Some(0), bad), failed);
    }

    #[test]
    fn subscription_type_to_plan() {
        let cases = [
            ("pro", Plan::Paid),
            ("team", Plan::Paid),
            ("enterprise", Plan::Paid),
            ("free", Plan::Free),
            ("other", Plan::Unknown),
        ];
        for (sub, want) in cases {
            let json = format!(r#"{{"loggedIn":true,"subscriptionType":"{sub}"}}"#);
            assert_eq!(parse(Some(0), &json), (Login::LoggedIn, want), "{sub}");
        }
        let api_key = r#"{"loggedIn":true,"authMethod":"api_key"}"#;
        assert_eq!(parse(Some(0), api_key), (Login::LoggedIn, Plan::Unknown));
    }
}
