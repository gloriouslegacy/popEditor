// agy: `-p /model --output-format json` 의 종료 코드로 판별(spec F2 가정, 단계 7 Windows 재판정). 계정 종류는 알 수 없다.
use chrono::{DateTime, Utc};

use super::provider::{CliOutput, Login, Plan, Provider, ProviderSpec};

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
}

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
}
