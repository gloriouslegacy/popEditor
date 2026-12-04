// 제공자 계약: 기능 표 한 행·CLI 출력·상태 판별 결과와 순수 트레이트(f2-ai-structure §3).
use chrono::{DateTime, Utc};

/// 기능 표 한 행. `key_env` 가 None 이면 API 키 방식을 고를 수 없다.
#[cfg_attr(not(test), allow(dead_code))] // F2 status.rs 에서 사용
pub(crate) struct ProviderSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub command: &'static str,
    pub key_env: Option<&'static str>,
    /// false 면 이미지 입력을 텍스트로 대체한다.
    pub image_input: bool,
}

/// 파서가 받아들이는 stdout+stderr 합의 상한. 넘으면 `Login::CheckFailed`.
pub(crate) const MAX_STATUS_OUTPUT: usize = 64 * 1024;

/// CLI 한 번 실행한 결과. `code` 가 None 이면 시그널·타임아웃으로 끝났다.
// Debug 를 derive 하지 않는다: stdout 에 이메일 등 개인정보가 들어 있어 로그로 새면 안 된다.
pub(crate) struct CliOutput {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl CliOutput {
    /// 파서 방어: 합이 `MAX_STATUS_OUTPUT` 을 넘으면 해석하지 않는다.
    pub fn too_large(&self) -> bool {
        self.stdout.len() + self.stderr.len() > MAX_STATUS_OUTPUT
    }

    #[cfg(test)]
    pub fn new(code: Option<i32>, stdout: &str, stderr: &str) -> Self {
        Self {
            code,
            stdout: stdout.to_string(),
            stderr: stderr.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Login {
    LoggedIn,
    Expired,
    LoggedOut,
    CheckFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Plan {
    Free,
    Paid,
    Unknown,
}

/// 순수 메서드만 둔다. 실행·마감·kill 은 exec/status 가 맡는다.
#[cfg_attr(not(test), allow(dead_code))] // F2 status.rs 에서 사용
pub(crate) trait Provider: Send + Sync {
    fn spec(&self) -> &'static ProviderSpec;
    fn status_args(&self) -> &'static [&'static str];
    /// 해석할 수 없으면 `Login::CheckFailed`. `now` 는 호출자가 만든 현재 시각.
    fn parse_status(&self, out: &CliOutput, now: DateTime<Utc>) -> (Login, Plan);
    // F6 자리(단계 4에서 추가):
    // fn run_args(&self, req: &RunRequest) -> Vec<OsString>;
    // fn classify(&self, out: &CliOutput) -> Result<String, RunErrorKind>;
}

#[cfg(test)]
mod tests {
    use super::super::{agy::Agy, claude::Claude, codex::Codex};
    use super::*;

    #[test]
    fn oversized_output_is_check_failed_for_all_parsers() {
        let stdout = format!(r#"{{"loggedIn":true}}{}"#, " ".repeat(MAX_STATUS_OUTPUT));
        let out = CliOutput::new(Some(0), &stdout, "");
        let providers: [&dyn Provider; 3] = [&Claude, &Codex, &Agy];
        for p in providers {
            let got = p.parse_status(&out, Utc::now());
            assert_eq!(got, (Login::CheckFailed, Plan::Unknown), "{}", p.spec().id);
        }
    }
}
