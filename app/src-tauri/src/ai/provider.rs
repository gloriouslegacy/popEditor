// 제공자 계약: 기능 표 한 행·CLI 출력·상태 판별 결과와 순수 트레이트(f2-ai-structure §3).
use std::ffi::OsString;
use std::path::PathBuf;

use chrono::{DateTime, Utc};

use super::overview::AuthKind;
use crate::redact;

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
    /// 앱이 만든 값만 argv 에 넣는다(사용자 문자열 금지, 프롬프트는 stdin). 권한 우회 플래그 금지.
    fn run_args(&self, req: &RunRequest) -> Vec<OsString>;
    /// 종료 0 일 때 stdout 봉투에서 시안 JSON 문자열을 꺼낸다. Err(로그용 이유)면 호출자는 `classify` 로 원인을 정한다.
    fn extract_payload(&self, stdout: &str) -> Result<String, &'static str>;
    /// 페이로드를 못 얻은 실행의 원인(s4-structure §3 판정 순서 5~8). 취소·마감·미설치는 호출자가 먼저 정한다.
    fn classify(&self, out: &CliOutput, auth: AuthKind) -> RunErrorKind;
}

/// codex `--output-schema` 가 읽는 작업 폴더 안 스키마 파일 이름. 호출자가 `RunRequest::schema` 를 여기에 쓴다.
#[cfg_attr(not(test), allow(dead_code))] // F6 run.rs 에서 사용
pub(crate) const SCHEMA_FILE: &str = "schema.json";

/// 실행 한 번의 argv 재료. 모두 앱이 만든 값이다(사용자 문자열 없음).
#[cfg_attr(not(test), allow(dead_code))] // F6 run.rs 에서 사용
pub(crate) struct RunRequest {
    /// 임시 작업 폴더(exec 의 cwd 와 같다).
    pub workdir: PathBuf,
    /// 와이어 JSON Schema 문자열(app/shared/ai/generate.schema.json).
    pub schema: String,
    /// 작업 폴더 안 첨부 복사본 `a<n>.<ext>`.
    pub attachments: Vec<PathBuf>,
}

/// CLI 쪽 실패 원인. `Cli.detail` 은 가림·200자 자름을 거친 첫 줄(비면 None).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RunErrorKind {
    Limit,
    Login,
    Key,
    Cli {
        detail: Option<String>,
    },
    /// 종료 0 인데 봉투에서 페이로드를 못 꺼냄 → 호출자의 형식 오류 재요청 대상.
    BadEnvelope,
}

/// 제공자별 문구(소문자). 한도가 인증보다 먼저 판정된다.
pub(super) struct Phrases {
    pub limit: &'static [&'static str],
    pub auth: &'static [&'static str],
}

/// 판정 순서 5~8 공통부. `reported` = 봉투가 알린 오류 문장(claude `is_error` 등).
pub(super) fn classify_failure(
    out: &CliOutput,
    auth: AuthKind,
    reported: Option<&str>,
    p: &Phrases,
) -> RunErrorKind {
    if out.code == Some(0) && reported.is_none() {
        return RunErrorKind::BadEnvelope;
    }
    let hay = format!("{}\n{}\n{}", out.stderr, out.stdout, reported.unwrap_or("")).to_lowercase();
    if p.limit.iter().any(|s| hay.contains(s)) {
        return RunErrorKind::Limit;
    }
    if p.auth.iter().any(|s| hay.contains(s)) {
        return auth_error(auth);
    }
    let detail = first_line(&out.stderr).or_else(|| first_line(reported.unwrap_or(&out.stdout)));
    RunErrorKind::Cli { detail }
}

/// 인증 거부는 인증 방식에 따라 키 거부와 로그인 필요로 나뉜다(spec F6).
pub(super) fn auth_error(auth: AuthKind) -> RunErrorKind {
    match auth {
        AuthKind::ApiKey => RunErrorKind::Key,
        AuthKind::Account => RunErrorKind::Login,
    }
}

/// 첫 비지 않은 줄 → 등록부 키·키 패턴 가림 → 200자.
fn first_line(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(
        redact::redact_registered(line)
            .chars()
            .take(MAX_DETAIL)
            .collect(),
    )
}

const MAX_DETAIL: usize = 200;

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

    #[test]
    fn run_args_have_no_permission_bypass_flags() {
        let req = RunRequest {
            workdir: "/w".into(),
            schema: r#"{"type":"object"}"#.into(),
            attachments: vec!["a1.png".into()],
        };
        let forbidden = ["dangerous", "bypass", "yolo", "full-auto", "skip-perm"];
        let providers: [&dyn Provider; 3] = [&Claude, &Codex, &Agy];
        for p in providers {
            for a in p.run_args(&req) {
                let a = a.to_string_lossy().to_lowercase();
                let id = p.spec().id;
                assert!(!forbidden.iter().any(|f| a.contains(f)), "{id}: {a}");
            }
        }
    }

    #[test]
    fn cli_detail_first_line_redacted_and_cut() {
        let key = format!("sk-ant-{}", "x".repeat(30));
        let long = format!("{}\n2nd", "가".repeat(300));
        let no_phrases = Phrases {
            limit: &[],
            auth: &[],
        };
        let detail = |stdout: &str, stderr: &str| {
            let out = CliOutput::new(Some(2), stdout, stderr);
            match classify_failure(&out, AuthKind::Account, None, &no_phrases) {
                RunErrorKind::Cli { detail } => detail,
                k => panic!("{k:?}"),
            }
        };
        assert_eq!(detail("out\n", "\n  err \nmore"), Some("err".into()));
        assert_eq!(detail(" \nout line\n", "  \n"), Some("out line".into()));
        assert_eq!(detail("", &long), Some("가".repeat(MAX_DETAIL)));
        let got = detail("", &format!("bad key {key}")).unwrap();
        assert!(!got.contains(&key) && got.ends_with("xxxx"), "{got}");
        assert_eq!(detail(" ", ""), None);
    }

    #[test]
    fn cli_detail_hides_registered_key() {
        let key = "h7r2-registered-detail-key-Qz81";
        redact::register_secret(key);
        let out = CliOutput::new(Some(2), "", &format!("denied {key} here"));
        let no_phrases = Phrases {
            limit: &[],
            auth: &[],
        };
        match classify_failure(&out, AuthKind::Account, None, &no_phrases) {
            RunErrorKind::Cli { detail: Some(d) } => assert!(!d.contains(key), "{d}"),
            k => panic!("{k:?}"),
        }
    }
}
