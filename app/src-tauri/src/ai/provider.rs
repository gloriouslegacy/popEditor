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

/// CLI 한 번 실행한 결과. `code` 가 None 이면 시그널·타임아웃으로 끝났다.
pub(crate) struct CliOutput {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[cfg(test)]
impl CliOutput {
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
