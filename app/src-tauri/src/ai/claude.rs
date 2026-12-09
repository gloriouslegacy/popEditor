// claude: `auth status --json` 의 loggedIn·loginExpiresAt·subscriptionType 으로 판별(ai-cli.md 실측).
use std::ffi::OsString;

use chrono::{DateTime, Utc};
use serde_json::Value;

use super::model::ModelChoice;
use super::overview::AuthKind;
use super::provider::{
    classify_failure, CliOutput, Login, Phrases, Plan, Provider, ProviderSpec, RunErrorKind,
    RunRequest,
};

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

    // `-p` + stdin 프롬프트 [추정 — 단계 7]. --add-dir 은 가변 인자라 맨 끝에 둔다.
    fn run_args(&self, req: &RunRequest) -> Vec<OsString> {
        let mut args: Vec<OsString> = ["-p", "--output-format", "json", "--json-schema"]
            .map(OsString::from)
            .into();
        args.push(req.schema.clone().into());
        if !req.attachments.is_empty() {
            args.push("--add-dir".into());
            args.push(req.workdir.clone().into());
        }
        args
    }

    // 봉투: `structured_output`(--json-schema) 우선, 없으면 `result` 문자열(ai-cli.md 실측).
    fn extract_payload(&self, stdout: &str) -> Result<String, &'static str> {
        let env: Value = serde_json::from_str(stdout.trim()).map_err(|_| "envelope not json")?;
        if reported(&env).is_some() {
            return Err("envelope is_error");
        }
        if let Some(v) = env.get("structured_output").filter(|v| !v.is_null()) {
            return Ok(v.to_string());
        }
        match env.get("result").and_then(Value::as_str) {
            Some(s) if !s.trim().is_empty() => Ok(s.to_owned()),
            _ => Err("envelope without payload"),
        }
    }

    fn classify(&self, out: &CliOutput, auth: AuthKind) -> RunErrorKind {
        let env = serde_json::from_str::<Value>(out.stdout.trim()).ok();
        classify_failure(out, auth, env.as_ref().and_then(reported), &PHRASES)
    }
}

/// `--model <전체 ID>`·`--effort <값>`(help 실측 2.1.340). None 이면 그 인자를 넣지 않는다(CLI 기본값·지정 안 함).
pub(super) fn model_args(choice: &ModelChoice) -> Vec<OsString> {
    let model = choice.model.map(|m| ["--model", m]);
    let effort = choice.effort.map(|e| ["--effort", e.as_str()]);
    model
        .into_iter()
        .chain(effort)
        .flatten()
        .map(OsString::from)
        .collect()
}

// `Not logged in` 은 실측, 나머지는 [추정 — 단계 7](ai-cli.md 참고 문구).
const PHRASES: Phrases = Phrases {
    limit: &["rate_limit", "usage limit", "credit balance is too low"],
    auth: &["not logged in", "authentication", "invalid api key"],
};

// `is_error:true` 봉투의 `result` 문장(없으면 빈 문장).
fn reported(env: &Value) -> Option<&str> {
    (env.get("is_error").and_then(Value::as_bool) == Some(true))
        .then(|| env.get("result").and_then(Value::as_str).unwrap_or(""))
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

    fn envelope(is_error: bool, result: &str) -> String {
        format!(r#"{{"type":"result","is_error":{is_error},"result":{result:?}}}"#)
    }

    #[test]
    fn run_args_add_dir_only_with_attachments() {
        let mut req = RunRequest {
            workdir: "/w".into(),
            schema: "{}".into(),
            attachments: vec![],
        };
        let base = ["-p", "--output-format", "json", "--json-schema", "{}"];
        assert_eq!(Claude.run_args(&req), base.map(OsString::from));
        req.attachments.push("a1.png".into());
        let mut want: Vec<OsString> = base.map(OsString::from).into();
        want.extend(["--add-dir", "/w"].map(OsString::from));
        assert_eq!(Claude.run_args(&req), want);
    }

    #[test]
    fn payload_prefers_structured_output_then_result() {
        let both = r#"{"is_error":false,"result":"text","structured_output":{"designs":[]}}"#;
        assert_eq!(Claude.extract_payload(both).unwrap(), r#"{"designs":[]}"#);
        let fenced = envelope(false, "```json\n{}\n```");
        assert_eq!(Claude.extract_payload(&fenced).unwrap(), "```json\n{}\n```");
        assert!(Claude.extract_payload(&envelope(false, " ")).is_err());
        assert!(Claude.extract_payload(&envelope(true, "x")).is_err());
        assert!(Claude.extract_payload("not json").is_err());
    }

    #[test]
    fn classify_table_by_auth_kind() {
        use AuthKind::{Account, ApiKey};
        use RunErrorKind::*;
        // 실측: 로그인 안 됨 → 종료 1, 봉투 is_error. 나머지 문구는 추정 고정본.
        let not_logged_in = envelope(true, "Not logged in · Please run /login");
        let bad_key = envelope(true, "Invalid API key · Fix external API key");
        let credit = envelope(true, "Credit balance is too low");
        let usage = envelope(true, "Claude AI usage limit reached|1765000000");
        let api500 = envelope(true, "API Error: 500");
        let context = envelope(true, "context limit reached");
        let cli = |d: &str| Cli {
            detail: Some(d.into()),
        };
        // (종료, stdout, stderr, 계정 로그인일 때). API 키 방식이면 Login 만 Key 로 바뀐다.
        let cases = [
            (Some(1), not_logged_in.as_str(), "", Login),
            (Some(1), bad_key.as_str(), "", Login),
            (Some(1), credit.as_str(), "", Limit),
            (Some(1), usage.as_str(), "", Limit),
            (Some(0), api500.as_str(), "", cli("API Error: 500")),
            (Some(1), context.as_str(), "", cli("context limit reached")),
            (Some(1), "", "Error: spawn\nat x", cli("Error: spawn")),
            (Some(1), "", "", Cli { detail: None }),
            (Some(0), "not json", "", BadEnvelope),
        ];
        for (code, stdout, stderr, account) in cases {
            let out = CliOutput::new(code, stdout, stderr);
            let api_key = Some(account.clone()).filter(|k| *k != Login).unwrap_or(Key);
            assert_eq!(Claude.classify(&out, Account), account, "{stdout}{stderr}");
            assert_eq!(Claude.classify(&out, ApiKey), api_key, "{stdout}{stderr}");
        }
    }
}
