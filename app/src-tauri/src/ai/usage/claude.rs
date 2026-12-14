// ai usage claude: 공식 CLI 의 `/usage` 출력에서 사용량 창을 읽는다(spec F13). 로그인 파일은 읽지 않는다.
use super::{model_name, percent, Failure, UsageWindow, WindowKind};
use crate::ai::exec::{self, ExecResult, ExecSpec};
use crate::ai::workdir::WorkDir;
use crate::ai::{discover, CLAUDE};
use chrono::{DateTime, Utc};
use popeditor_core::limits;
use serde_json::Value;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

/// `--tools` 는 값을 여러 개 받으므로 빈 값 바로 뒤에 다른 옵션을 둔다(뒤 인자를 삼키지 않게).
const ARGS: [&str; 11] = [
    "-p",
    "/usage",
    "--output-format",
    "json",
    "--verbose",
    "--no-session-persistence",
    "--safe-mode",
    "--tools",
    "",
    "--permission-mode",
    "dontAsk",
];

/// 조회 한 번. `cancel` 이 서거나 마감을 넘기면 CLI 트리를 죽이고 끝난다.
pub(crate) fn fetch(cancel: Arc<AtomicBool>) -> Result<Vec<UsageWindow>, Failure> {
    let deadline = Duration::from_secs(limits::get().usage_cli_deadline_secs);
    fetch_with(discover::locate, deadline, cancel)
}

pub(super) fn fetch_with(
    locate: impl Fn(&str) -> Option<PathBuf>,
    deadline: Duration,
    cancel: Arc<AtomicBool>,
) -> Result<Vec<UsageWindow>, Failure> {
    let program = locate(CLAUDE.command).ok_or(Failure::Missing)?;
    let work = WorkDir::create().map_err(|e| Failure::Exec(e.kind()))?;
    let spec = ExecSpec {
        program,
        args: ARGS.iter().map(OsString::from).collect(),
        stdin: None,
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: work.path().to_path_buf(),
        deadline,
        max_output: limits::get().usage_output_max_bytes,
        cancel: Some(cancel),
    };
    match exec::run(&spec) {
        ExecResult::Ran(o) if o.timed_out => Err(Failure::Timeout),
        ExecResult::Ran(o) if o.truncated => Err(Failure::TooLarge),
        ExecResult::Ran(o) => parse(&o.out.stdout).ok_or(Failure::Unreadable),
        ExecResult::Cancelled => Err(Failure::Cancelled),
        ExecResult::NotFound => Err(Failure::Missing),
        ExecResult::Failed(e) => Err(Failure::Exec(e.kind())),
    }
}

/// 출력 배열에서 `usage_report` 를 가진 원소의 창 목록. 쓸 수 있는 창이 없으면 None.
/// 같은 종류(모델별은 같은 이름)는 첫 건만, 상한을 넘는 창은 버린다.
fn parse(stdout: &str) -> Option<Vec<UsageWindow>> {
    let items: Vec<Value> = serde_json::from_str(stdout).ok()?;
    let found = items
        .iter()
        .find_map(|i| i.pointer("/usage_report/rate_limits/limits")?.as_array())?
        .iter()
        .filter_map(window);
    let mut windows: Vec<UsageWindow> = Vec::new();
    for w in found {
        if windows.len() == limits::get().usage_windows_max {
            break;
        }
        if windows.iter().all(|seen| seen.kind != w.kind) {
            windows.push(w);
        }
    }
    (!windows.is_empty()).then_some(windows)
}

/// 모르는 kind, 숫자가 아닌 percent, 이름 없는 모델별 창은 건너뛴다.
fn window(limit: &Value) -> Option<UsageWindow> {
    let kind = match limit["kind"].as_str()? {
        "session" => WindowKind::FiveHour,
        "weekly_all" => WindowKind::Weekly,
        "weekly_scoped" => {
            let name = limit["scope"]["model"]["display_name"].as_str()?;
            WindowKind::ModelWeekly(model_name(name)?)
        }
        _ => return None,
    };
    let resets_at = limit["resets_at"]
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.with_timezone(&Utc));
    Some(UsageWindow {
        kind,
        used_percent: percent(&limit["percent"])?,
        resets_at,
    })
}

#[cfg(test)]
#[path = "claude_tests.rs"]
mod tests;
