// agy: `login --status` 의 종료 코드만으로 판별(spec F2). 로그아웃 상태의 `-p` 는 브라우저 로그인을 시작하므로 쓰지 않는다.
// 로그인 상태의 출력 문구는 [모름]이라 판정에 쓰지 않는다. 계정 종류는 알 수 없다.
use std::ffi::OsString;

use chrono::{DateTime, Utc};
use serde_json::Value;

use super::provider::{
    classify_failure, CliOutput, Login, Phrases, Plan, Provider, ProviderSpec, RunErrorKind,
    RunRequest,
};

pub(super) struct Agy;

impl Provider for Agy {
    fn spec(&self) -> &'static ProviderSpec {
        &super::AGY
    }

    fn status_args(&self) -> &'static [&'static str] {
        &["login", "--status"]
    }

    // 그 밖의 종료(옵션이 없는 옛 버전 포함)·시간 초과(None)는 확인 실패.
    fn parse_status(&self, out: &CliOutput, _now: DateTime<Utc>) -> (Login, Plan) {
        let login = match out.code {
            _ if out.too_large() => Login::CheckFailed,
            Some(0) => Login::LoggedIn,
            Some(1) => Login::LoggedOut,
            _ => Login::CheckFailed,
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
    fn classify(&self, out: &CliOutput) -> RunErrorKind {
        if out.code == Some(41) {
            return RunErrorKind::Login;
        }
        let v = serde_json::from_str::<Value>(out.stdout.trim()).unwrap_or_default();
        let reported = match &v["error"] {
            Value::String(s) => Some(s.as_str()),
            e => e["message"].as_str(),
        };
        classify_failure(out, reported, &PHRASES)
    }
}

// `exhausted your quota`(ai-cli.md 참고 문구)·`Auth method`(gemini 실측), 나머지 [추정] [단계 7 agy 재확인].
const PHRASES: Phrases = Phrases {
    limit: &[
        "exhausted your quota",
        "individual quota reached",
        "weekly quota reached",
        "third-party quota reached",
        "resource_exhausted",
        "prepaid balance is insufficient",
    ],
    auth: &["auth method"],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_args_never_start_a_prompt() {
        let args = Agy.status_args();
        assert_eq!(args, ["login", "--status"]);
        for flag in ["-p", "--print", "--prompt"] {
            assert!(!args.contains(&flag), "{flag}");
        }
    }

    #[test]
    fn exit_code_table() {
        // 1 = 로그인 안 됨(Linux agy 1.5.31 실측 stderr). 출력 문구는 판정에 쓰지 않는다.
        let not_signed_in = "Error: not signed in; run 'agy login' to sign in\n";
        let cases = [
            (Some(0), "", "", Login::LoggedIn),
            (Some(0), "anything", "", Login::LoggedIn),
            (Some(1), "", not_signed_in, Login::LoggedOut),
            (Some(1), "signed in", "", Login::LoggedOut),
            (Some(2), "", "unknown flag: --status", Login::CheckFailed),
            (Some(41), "", "", Login::CheckFailed),
            (Some(127), "", "", Login::CheckFailed),
            (None, "", "", Login::CheckFailed),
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
    fn classify_table() {
        use RunErrorKind::*;
        // 41·Auth method 는 gemini 실측 본뜸, quota 는 참고 문구.
        let no_auth = "Please set an Auth method in your settings.json or GEMINI_API_KEY\n";
        let quota = "You have exhausted your quota on this model.\n";
        let err_json = r#"{"error":{"type":"ApiError","message":"overloaded"}}"#;
        let overloaded = Cli {
            detail: Some("overloaded".into()),
        };
        // (종료, stdout, stderr, 원인)
        let cases = [
            (Some(41), "", "", Login),
            (Some(1), "", no_auth, Login),
            (Some(1), "", quota, Limit),
            (Some(0), err_json, "", overloaded),
            (Some(1), "", "", Cli { detail: None }),
            (Some(0), "not json", "", BadEnvelope),
        ];
        for (code, stdout, stderr, want) in cases {
            let out = CliOutput::new(code, stdout, stderr);
            assert_eq!(Agy.classify(&out), want, "{stdout}{stderr}");
        }
    }

    #[test]
    fn quota_lines_are_limit_only_on_failure() {
        for line in [
            "Individual quota reached.",
            "Weekly quota reached.",
            "Third-party quota reached.",
            "429 RESOURCE_EXHAUSTED",
            "Your prepaid balance is insufficient.",
        ] {
            let failed = CliOutput::new(Some(1), "", line);
            assert_eq!(Agy.classify(&failed), RunErrorKind::Limit, "{line}");
            let ok = format!(r#"{{"response":{line:?}}}"#);
            assert_eq!(Agy.extract_payload(&ok).unwrap(), line);
            let ok = CliOutput::new(Some(0), &ok, "");
            assert_eq!(Agy.classify(&ok), RunErrorKind::BadEnvelope, "{line}");
        }
    }
}
