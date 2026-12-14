// ai auth cli_logout: CLI 로그아웃 한 번(design/connect.md V-7, spec F12 T12.15). 대상 표는 cli_plan.
// 로그아웃은 exec 로 한 번 실행한다. 단독 `로그아웃` 과 `다른 계정으로 로그인` 의 앞 단계(cli_login)가 같이 쓴다.
use super::super::conn::short_name;
use super::super::discover;
use super::super::exec::{self, ExecResult, ExecSpec};
use super::super::workdir::WorkDir;
use super::cli_plan::{provider, Plan};
use crate::error::{AppError, ErrorCode};
use std::ffi::OsString;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// 로그아웃 한 번(`plan.logout_deadline` 마감, `cancel` 이 서면 E_CANCELLED). 상태 재확인은 호출자 몫.
pub(crate) fn logout(conn: &str, cancel: Arc<AtomicBool>) -> Result<(), AppError> {
    logout_with(&Plan::find(conn, discover::locate)?, cancel)
}

pub(super) fn logout_with(plan: &Plan, cancel: Arc<AtomicBool>) -> Result<(), AppError> {
    let dir = WorkDir::create().map_err(|e| cli_error(plan.conn, "work dir").with_cause(e))?;
    logout_in(plan, dir.path(), Some(cancel))
}

/// `cwd` 에서 로그아웃 한 번. `cancel` 이 서면 트리를 죽이고 E_CANCELLED.
pub(super) fn logout_in(
    plan: &Plan,
    cwd: &Path,
    cancel: Option<Arc<AtomicBool>>,
) -> Result<(), AppError> {
    let spec = ExecSpec {
        program: plan.program.clone(),
        args: plan.logout.iter().map(OsString::from).collect(),
        stdin: None,
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: cwd.to_path_buf(),
        deadline: plan.logout_deadline,
        max_output: popeditor_core::limits::get().cli_login_output_max_bytes,
        cancel,
    };
    match exec::run(&spec) {
        ExecResult::Ran(o) if o.timed_out => {
            Err(failed(plan.conn).with_cause("cli logout deadline exceeded"))
        }
        ExecResult::Ran(o) if o.out.code == Some(0) => Ok(()),
        ExecResult::Ran(o) => {
            Err(failed(plan.conn).with_cause(format!("cli logout exit={:?}", o.out.code)))
        }
        ExecResult::Cancelled => Err(AppError::new(ErrorCode::Cancelled, &[])),
        ExecResult::NotFound => Err(AppError::new(ErrorCode::CliMissing, &provider(plan.conn))),
        ExecResult::Failed(e) => Err(cli_error(plan.conn, "spawn").with_cause(e)),
    }
}

/// 마감 초과·0 아닌 종료(spec F12, 메인 결정 2026-12-10): E_LOGIN, 카드는 params `card` 의 문구 키로 보인다.
fn failed(conn: &'static str) -> AppError {
    let params = [
        ("provider", short_name(conn)),
        ("card", "L_AI_LOGOUT_FAILED"),
    ];
    AppError::new(ErrorCode::Login, &params)
}

fn cli_error(conn: &'static str, detail: &str) -> AppError {
    let params = [("provider", short_name(conn)), ("detail", detail)];
    AppError::new(ErrorCode::Cli, &params)
}
