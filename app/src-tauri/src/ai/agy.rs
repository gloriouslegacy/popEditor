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
        let login = match out.code {
            Some(0) => Login::LoggedIn,
            Some(_) => Login::LoggedOut,
            None => Login::CheckFailed,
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
        let cases = [
            (Some(0), "", Login::LoggedIn),
            (Some(1), "", Login::LoggedOut),
            (Some(41), no_auth, Login::LoggedOut),
            (None, "", Login::CheckFailed),
        ];
        for (code, stderr, want) in cases {
            let got = Agy.parse_status(&CliOutput::new(code, "", stderr), Utc::now());
            assert_eq!(got, (want, Plan::Unknown), "{code:?}");
        }
    }
}
