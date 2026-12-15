// ai auth cli_plan: CLI 로그인·로그아웃 공용 대상(design/connect.md V-7, spec F12) — 고정 인자·실행 파일·마감과
// 그 대상의 로그인 명령·출력 줄 읽기·받아들이는 주소·붙여넣기 코드 형식. 프로세스를 띄우고 지켜보는 일은 cli_login·cli_logout.
use super::super::conn::label_key;
use super::super::{exec, keys, links, PROVIDERS};
use crate::error::{AppError, ErrorCode};
use crate::platform;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// (연결, 로그인 인자, 로그아웃 인자). 고정 인자만, 권한 우회 플래그 없음. agy 는 세션을 만들지 않는다(F12).
pub(super) const ARGS: [(&str, &[&str], &[&str]); 2] = [
    ("claude", &["auth", "login"], &["auth", "logout"]),
    ("codex", &["login"], &["logout"]),
];

/// 실행 파일·고정 인자·마감(테스트는 짧은 마감을 넣는다).
pub(super) struct Plan {
    pub(super) conn: &'static str,
    pub(super) program: PathBuf,
    pub(super) login: &'static [&'static str],
    pub(super) logout: &'static [&'static str],
    pub(super) login_deadline: Duration,
    pub(super) logout_deadline: Duration,
}

impl Plan {
    /// 로그인 버튼이 있는 CLI 연결만(아니면 E_FORMAT), 실행 파일이 없으면 E_CLI_MISSING.
    pub(super) fn find(
        conn: &str,
        locate: impl Fn(&str) -> Option<PathBuf>,
    ) -> Result<Self, AppError> {
        let (conn, login, logout) = *ARGS.iter().find(|a| a.0 == conn).ok_or_else(conn_error)?;
        let spec = (PROVIDERS.iter().map(|p| p.spec()))
            .find(|s| s.id == conn)
            .ok_or_else(conn_error)?;
        let program = locate(spec.command)
            .ok_or_else(|| AppError::new(ErrorCode::CliMissing, &provider(conn)))?;
        let limits = popeditor_core::limits::get();
        Ok(Self {
            conn,
            program,
            login,
            logout,
            login_deadline: Duration::from_secs(limits.cli_login_deadline_secs),
            logout_deadline: Duration::from_secs(limits.cli_logout_deadline_secs),
        })
    }
}

/// 고정 인자·stdin/stdout/stderr 파이프. env 정리는 exec 와 같은 `base_command`, 키 env 는 넣지 않는다.
pub(super) fn login_command(plan: &Plan, cwd: &Path) -> Command {
    let mut cmd = exec::base_command(&plan.program, cwd);
    cmd.args(plan.login)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    platform::prepare_child(&mut cmd);
    cmd
}

/// 공백·제어 문자로 자른 토큰에서 첫 `https://` 부터가 주소 후보(앞은 색·링크 제어 문자열의 나머지). `links` 검사를 통과한 첫 후보.
pub(super) fn find_url<'a>(conn: &str, line: &'a str) -> Option<&'a str> {
    let target = format!("login:{conn}");
    line.split(|c: char| c.is_whitespace() || c.is_control())
        .filter_map(|t| t.find("https://").map(|at| &t[at..]))
        .find_map(|url| links::resolve(&target, Some(url)))
}

/// 출력 줄마다 `on`. 두 스트림이 `budget` 바이트를 나눠 쓰고, 다 쓰면 나머지는 읽어서 버린다.
pub(super) fn read_lines(
    src: impl Read,
    budget: &Mutex<usize>,
    mut on: impl FnMut(&str),
) -> io::Result<()> {
    let lock = || budget.lock().unwrap_or_else(PoisonError::into_inner);
    let mut src = BufReader::new(src);
    let mut line = Vec::new();
    loop {
        let left = *lock();
        if left == 0 {
            io::copy(&mut src, &mut io::sink())?;
            return Ok(());
        }
        line.clear();
        let n = (&mut src).take(left as u64).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        let mut left = lock();
        *left = left.saturating_sub(n);
        drop(left);
        on(&String::from_utf8_lossy(&line));
    }
}

/// 붙여넣기 코드: 1~`cliLoginCodeMaxChars`자·공백·제어 문자 없음, 어긋나면 E_FORMAT(코드는 넣지 않음).
/// 예시는 문구 키, 그 `{max}` 는 화면이 같은 params 의 `max` 로 채운다(F14).
pub(super) fn check_code(code: &str) -> Result<(), AppError> {
    let n = code.chars().count();
    let max = popeditor_core::limits::get().cli_login_code_max_chars;
    if (1..=max).contains(&n) && !code.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Ok(());
    }
    let max = max.to_string();
    let params = [
        ("field", "loginCode"),
        ("example", keys::KEY_EXAMPLE),
        ("max", max.as_str()),
    ];
    Err(AppError::new(ErrorCode::Format, &params))
}

/// 오류 params `provider` = conn 표의 문구 키 `L_CONN_<ID>`(F14). 표에 없는 id 는 그대로.
pub(super) fn provider(conn: &'static str) -> [(&'static str, &'static str); 1] {
    [("provider", label_key(conn))]
}

pub(super) fn conn_error() -> AppError {
    let params = [("field", "provider"), ("example", "claude")];
    AppError::new(ErrorCode::Format, &params)
}
