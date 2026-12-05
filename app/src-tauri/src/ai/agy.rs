// agy: `-p /model --output-format json` 의 종료 코드로 판별(spec F2 가정, 단계 7 Windows 재판정). 계정 종류는 알 수 없다.
use std::ffi::OsString;

use chrono::{DateTime, Utc};
use serde_json::Value;

use super::overview::AuthKind;
use super::provider::{
    auth_error, classify_failure, CliOutput, Login, Phrases, Plan, Provider, ProviderSpec,
    RunErrorKind, RunRequest,
};

pub(super) struct Agy;

impl Provider for Agy {
    fn spec(&self) -> &'static ProviderSpec {
        &super::AGY
    }

    fn status_args(&self) -> &'static [&'static str] {
        &["-p", "/model", "--output-format", "json"]
    }

    fn parse_status(&self, out: &CliOutput, _now: DateTime<Utc>) -> (Login, Plan) {
        let is_json = || serde_json::from_str::<serde_json::Value>(out.stdout.trim()).is_ok();
        let login = match out.code {
            _ if out.too_large() => Login::CheckFailed,
            Some(0) if is_json() => Login::LoggedIn,
            // 126·127 = 실행 불가(권한·명령 없음). 그 밖의 실패 종료는 안 됨(단계 7 Windows 재판정).
            Some(0 | 126 | 127) | None => Login::CheckFailed,
            Some(_) => Login::LoggedOut,
        };
        (login, Plan::Unknown)
    }

    // 스키마 옵션·이미지 입력 없음: 스키마는 프롬프트(stdin) 안 예시로 준다. `-p` + stdin [추정 — 단계 7].
    fn run_args(&self, _req: &RunRequest) -> Vec<OsString> {
        ["-p", "--output-format", "json"].map(OsString::from).into()
    }

    // JSON 출력의 `response` 문자열(gemini `-o json` 모양) [추정 — 단계 7]. 코드펜스 제거는 core extract_json.
    fn extract_payload(&self, stdout: &str) -> Result<String, &'static str> {
        let v: Value = serde_json::from_str(stdout.trim()).map_err(|_| "output not json")?;
        match v["response"].as_str() {
            Some(s) if !s.trim().is_empty() && v["error"].is_null() => Ok(s.to_owned()),
            _ => Err("output without response"),
        }
    }

    // 종료 41 = 인증 없음(gemini 실측). 그 밖은 문구로.
    fn classify(&self, out: &CliOutput, auth: AuthKind) -> RunErrorKind {
        if out.code == Some(41) {
            return auth_error(auth);
        }
        let v = serde_json::from_str::<Value>(out.stdout.trim()).unwrap_or_default();
        let reported = match &v["error"] {
            Value::String(s) => Some(s.as_str()),
            e => e["message"].as_str(),
        };
        classify_failure(out, auth, reported, &PHRASES)
    }
}

// `exhausted your quota`(ai-cli.md 참고 문구)·`Auth method`(gemini 실측) [단계 7 agy 재확인].
const PHRASES: Phrases = Phrases {
    limit: &["exhausted your quota"],
    auth: &["auth method"],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_table() {
        // 41 = 인증 없음(gemini 실측 stderr 문구 본뜸).
        let no_auth = "Please set an Auth method ... GEMINI_API_KEY";
        let json = " {\"model\":\"x\"}\n";
        let cases = [
            (Some(0), json, "", Login::LoggedIn),
            (Some(0), "", "", Login::CheckFailed),
            (Some(0), "  \n", "", Login::CheckFailed),
            (Some(0), "not json", "", Login::CheckFailed),
            (Some(1), "", "", Login::LoggedOut),
            (Some(41), "", no_auth, Login::LoggedOut),
            (Some(126), "", "", Login::CheckFailed),
            (Some(127), "", "", Login::CheckFailed),
            (None, json, "", Login::CheckFailed),
        ];
        for (code, stdout, stderr, want) in cases {
            let got = Agy.parse_status(&CliOutput::new(code, stdout, stderr), Utc::now());
            assert_eq!(got, (want, Plan::Unknown), "{code:?}");
        }
    }

    #[test]
    fn run_args_fixed_without_schema_or_images() {
        let req = RunRequest {
            workdir: "/w".into(),
            schema: "{}".into(),
            attachments: vec!["a1.png".into()],
        };
        let want = ["-p", "--output-format", "json"].map(OsString::from);
        assert_eq!(Agy.run_args(&req), want);
    }

    #[test]
    fn payload_is_response_text() {
        let ok = r#"{"response":"```json\n{}\n```","stats":{}}"#;
        assert_eq!(Agy.extract_payload(ok).unwrap(), "```json\n{}\n```");
        let with_error = r#"{"response":"x","error":{"message":"m"}}"#;
        assert!(Agy.extract_payload(with_error).is_err());
        assert!(Agy.extract_payload(r#"{"response":""}"#).is_err());
        assert!(Agy.extract_payload("not json").is_err());
    }

    #[test]
    fn classify_table_by_auth_kind() {
        use AuthKind::{Account, ApiKey};
        use RunErrorKind::*;
        // 41·Auth method 는 gemini 실측 본뜸, quota 는 참고 문구.
        let no_auth = "Please set an Auth method in your settings.json or GEMINI_API_KEY\n";
        let quota = "You have exhausted your quota on this model.\n";
        let err_json = r#"{"error":{"type":"ApiError","message":"overloaded"}}"#;
        let overloaded = Cli {
            detail: Some("overloaded".into()),
        };
        // (종료, stdout, stderr, 계정 로그인일 때). API 키 방식이면 Login 만 Key 로 바뀐다.
        let cases = [
            (Some(41), "", "", Login),
            (Some(1), "", no_auth, Login),
            (Some(1), "", quota, Limit),
            (Some(0), err_json, "", overloaded),
            (Some(1), "", "", Cli { detail: None }),
            (Some(0), "not json", "", BadEnvelope),
        ];
        for (code, stdout, stderr, account) in cases {
            let out = CliOutput::new(code, stdout, stderr);
            let api_key = Some(account.clone()).filter(|k| *k != Login).unwrap_or(Key);
            assert_eq!(Agy.classify(&out, Account), account, "{stdout}{stderr}");
            assert_eq!(Agy.classify(&out, ApiKey), api_key, "{stdout}{stderr}");
        }
    }
}
