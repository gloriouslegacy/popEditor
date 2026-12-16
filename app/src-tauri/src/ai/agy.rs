// agy: `login --status` 의 종료 코드만으로 판별(spec F2). 로그아웃 상태의 `-p` 는 브라우저 로그인을 시작하므로 쓰지 않는다.
// 로그인 상태의 출력 문구는 [모름]이라 판정에 쓰지 않는다. 계정 종류는 알 수 없다.
use std::ffi::OsString;

use chrono::{DateTime, Utc};
use serde_json::{json, Value};

use super::model::ModelChoice;
use super::provider::{
    classify_failure, CliOutput, Login, Phrases, Plan, Provider, ProviderSpec, RunErrorKind,
    RunRequest,
};

/// 모델 목록 명령(1.5.31 실측, 줄마다 `<id>\t<표시 이름>`). 로그인·브라우저를 시작하지 않는다.
pub(super) const MODELS_ARGS: [&str; 1] = ["models"];

/// 탭이 있는 줄의 (id, 표시 이름). id·이름·개수 검사는 등록부(`fetched`) 몫(캐시 파일 읽기와 같은 검사).
pub(super) fn models(stdout: &str) -> Vec<(String, String)> {
    (stdout.lines())
        .filter_map(|l| l.split_once('\t'))
        .map(|(id, name)| (id.to_owned(), name.to_owned()))
        .collect()
}

/// `--model <id>`(1.5.31 실측). 강도는 id 에 들어 있어 따로 넘기지 않는다.
pub(super) fn model_args(choice: &ModelChoice) -> Vec<OsString> {
    choice
        .model
        .map_or_else(Vec::new, |m| vec!["--model".into(), m.into()])
}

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

    // 1.5.31·1.5.32 의 `-p` 는 값을 받고 stdin 을 읽지 않는다(실측). stream-json 입력은 stdin 의 NDJSON 한 줄을
    // 한 턴으로 읽어 인자 길이 한도가 없다. 스키마는 프롬프트 안 예시로 준다. 이미지 입력 없음.
    fn run_args(&self, _req: &RunRequest) -> Vec<OsString> {
        [
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ]
        .map(OsString::from)
        .into()
    }

    // 1.5.32 실측 입력 꼴. 줄바꿈은 JSON 이스케이프로 한 줄에 들어간다.
    fn stdin(&self, prompt: &str) -> Vec<u8> {
        let line = json!({ "event": "user", "message": { "content": prompt } });
        format!("{line}\n").into_bytes()
    }

    // 마지막 result 줄의 `response`(1.5.32 실측). `status` 가 있으면 SUCCESS 만. 코드펜스 제거는 core extract_json.
    fn extract_payload(&self, stdout: &str) -> Result<String, &'static str> {
        let r = result(stdout).ok_or("output without result")?;
        let success = r.get("status").is_none_or(|s| *s == "SUCCESS");
        match r["response"].as_str() {
            Some(s) if success && !s.trim().is_empty() && r["error"].is_null() => Ok(s.to_owned()),
            _ => Err("output without response"),
        }
    }

    // 종료 41 = 인증 없음(gemini 실측). 그 밖은 문구로.
    fn classify(&self, out: &CliOutput) -> RunErrorKind {
        if out.code == Some(41) {
            return RunErrorKind::Login;
        }
        let r = result(&out.stdout).unwrap_or_default();
        let reported = match &r["error"] {
            Value::String(s) => Some(s.as_str()),
            e => e["message"].as_str(),
        };
        // stdout 첫 줄은 모델 글이 든 step_update 라 detail 로 쓰지 않는다(stderr·result.error 만).
        match classify_failure(out, reported, &PHRASES) {
            RunErrorKind::Cli { .. } if reported.is_none() && out.stderr.trim().is_empty() => {
                RunErrorKind::Cli { detail: None }
            }
            kind => kind,
        }
    }
}

/// stream-json 출력의 마지막 `{"event":"result","result":{…}}` 줄의 `result`. 앞의 `step_update` 줄은 건너뛴다.
fn result(stdout: &str) -> Option<Value> {
    stdout
        .lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["event"] == "result")
        .map(|mut v| v["result"].take())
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
    fn model_lines_split_at_first_tab() {
        let out = "gemini-4-hydrogen-medium\tGemini 4 Hydrogen\nno-tab\nempty\t\r\nx\ta\tb\n";
        let pair = |id: &str, name: &str| (id.to_owned(), name.to_owned());
        let want = [
            pair("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen"),
            pair("empty", ""),
            pair("x", "a\tb"),
        ];
        assert_eq!(models(out), want);
        assert!(models("").is_empty());
    }

    #[test]
    fn model_args_only_when_model_set() {
        let pick = |model| ModelChoice {
            model,
            effort: None,
        };
        let want = ["--model", "gemini-4-neon-low"].map(OsString::from);
        assert_eq!(model_args(&pick(Some("gemini-4-neon-low"))), want);
        assert!(model_args(&pick(None)).is_empty());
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
        let want = [
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ];
        assert_eq!(Agy.run_args(&req), want.map(OsString::from));
    }

    #[test]
    fn stdin_is_one_user_line_with_the_whole_prompt() {
        let prompt = "-p \"quoted\"\n두 번째 줄";
        let bytes = Agy.stdin(prompt);
        let text = String::from_utf8(bytes).unwrap();
        assert_eq!(text.matches('\n').count(), 1, "{text}");
        assert!(text.ends_with('\n'));
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            v,
            json!({ "event": "user", "message": { "content": prompt } })
        );
    }

    /// 1.5.32 실측 출력 꼴: 진행 줄 뒤 마지막 result 줄.
    fn stream(result: &str) -> String {
        let step = r#"{"event":"step_update","step_update":{"text_delta":"{\"x\":1}"}}"#;
        format!("{step}\n{{\"event\":\"result\",\"result\":{result}}}\n")
    }

    #[test]
    fn payload_is_last_result_response() {
        let ok = stream(r#"{"status":"SUCCESS","response":"```json\n{}\n```","num_turns":1}"#);
        assert_eq!(Agy.extract_payload(&ok).unwrap(), "```json\n{}\n```");
        let failed = stream(r#"{"status":"ERROR","response":"x","error":"boom"}"#);
        assert!(Agy.extract_payload(&failed).is_err());
        let error_without_message = stream(r#"{"status":"ERROR","response":"x"}"#);
        assert!(Agy.extract_payload(&error_without_message).is_err());
        let no_status = stream(r#"{"response":"x"}"#);
        assert_eq!(Agy.extract_payload(&no_status).unwrap(), "x");
        assert!(Agy.extract_payload(&stream(r#"{"response":""}"#)).is_err());
        let no_result = r#"{"event":"step_update","step_update":{}}"#;
        assert!(Agy.extract_payload(no_result).is_err());
        assert!(Agy.extract_payload(r#"{"response":"x"}"#).is_err());
        assert!(Agy.extract_payload("not json").is_err());
    }

    #[test]
    fn classify_table() {
        use RunErrorKind::*;
        // 41·Auth method 는 gemini 실측 본뜸, quota 는 참고 문구.
        let no_auth = "Please set an Auth method in your settings.json or GEMINI_API_KEY\n";
        let quota = "You have exhausted your quota on this model.\n";
        let err_json = stream(r#"{"status":"ERROR","response":"","error":"overloaded"}"#);
        let err_json = err_json.as_str();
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

    /// 결과 줄 없이 끝나면 모델 글이 든 stdout 첫 줄을 detail 로 쓰지 않는다. 공용 classify_failure(claude·codex)는 그대로.
    #[test]
    fn failure_detail_never_comes_from_model_text() {
        let steps = r#"{"event":"step_update","step_update":{"text_delta":"model text /home/u"}}"#;
        let silent = CliOutput::new(Some(1), steps, "");
        assert_eq!(Agy.classify(&silent), RunErrorKind::Cli { detail: None });
        let shared = classify_failure(&silent, None, &PHRASES);
        assert_eq!(
            shared,
            RunErrorKind::Cli {
                detail: Some(steps.into())
            }
        );
        let with_stderr = CliOutput::new(Some(1), steps, "error: boom\n");
        let want = RunErrorKind::Cli {
            detail: Some("error: boom".into()),
        };
        assert_eq!(Agy.classify(&with_stderr), want);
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
            let ok = stream(&format!(r#"{{"response":{line:?}}}"#));
            assert_eq!(Agy.extract_payload(&ok).unwrap(), line);
            let ok = CliOutput::new(Some(0), &ok, "");
            assert_eq!(Agy.classify(&ok), RunErrorKind::BadEnvelope, "{line}");
        }
    }
}
