// codex: `login status` 의 종료 코드와 `Not logged in` 문구로 판별(ai-cli.md 실측). 계정 종류는 알 수 없다.
use chrono::{DateTime, Utc};

use super::provider::{CliOutput, Login, Plan, Provider, ProviderSpec};

pub(super) struct Codex;

impl Provider for Codex {
    fn spec(&self) -> &'static ProviderSpec {
        &super::CODEX
    }

    fn status_args(&self) -> &'static [&'static str] {
        &["login", "status"]
    }

    fn parse_status(&self, out: &CliOutput, _now: DateTime<Utc>) -> (Login, Plan) {
        let not_logged_in = |s: &str| s.contains("Not logged in");
        let login = match out.code {
            _ if out.too_large() => Login::CheckFailed,
            Some(0) => Login::LoggedIn,
            Some(1) if not_logged_in(&out.stdout) || not_logged_in(&out.stderr) => Login::LoggedOut,
            _ => Login::CheckFailed,
        };
        (login, Plan::Unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(code: Option<i32>, stdout: &str, stderr: &str) -> Login {
        let (login, plan) = Codex.parse_status(&CliOutput::new(code, stdout, stderr), Utc::now());
        assert_eq!(plan, Plan::Unknown);
        login
    }

    #[test]
    fn exit_code_and_text_table() {
        let other = "Error: failed to read auth.json\n";
        assert_eq!(parse(Some(0), "Logged in\n", ""), Login::LoggedIn);
        assert_eq!(parse(Some(1), "Not logged in\n", ""), Login::LoggedOut);
        assert_eq!(parse(Some(1), "", "Not logged in\n"), Login::LoggedOut);
        assert_eq!(parse(Some(1), "", other), Login::CheckFailed);
        assert_eq!(parse(Some(2), "Not logged in\n", ""), Login::CheckFailed);
        assert_eq!(parse(None, "Not logged in\n", ""), Login::CheckFailed);
    }
}
