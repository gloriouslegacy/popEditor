// ai usage agy: 공식 CLI 로 Antigravity 사용량을 읽는다(spec F13). 버전에 따라 명령이 다르고, 버전을 모르면 띄우지 않는다.
// 출력 칸 이름(`command.data.groups[].buckets[]`)·묶음 이름·창 값·턴 수 칸은 [추정 — 단계 7].
use super::{percent, Failure, UsageWindow, WindowKind};
use crate::ai::exec::{self, ExecResult, ExecSpec};
use crate::ai::provider::CliOutput;
use crate::ai::workdir::WorkDir;
use crate::ai::{discover, AGY};
use chrono::{DateTime, Utc};
use popeditor_core::limits;
use serde_json::Value;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

type Version = (u32, u32, u32);

/// 이 버전부터 `agy usage`. 기본 출력은 표라서 JSON 을 요청한다(1.5.32 실측, 1.5.22 의 옵션 지원은 [모름]).
const USAGE_SINCE: Version = (1, 5, 22);
/// 이 버전부터 `agy -p /usage`. 더 옛 버전은 조회하지 않는다.
const PROMPT_SINCE: Version = (1, 1, 11);
/// 값이 1 이상이면 모델을 실행한 흔적으로 보는 칸(어느 깊이든).
const TURN_KEYS: [&str; 2] = ["num_turns", "turns"];

/// 응답에 모델을 실행한 흔적이 보이면 앱을 끌 때까지 다시 조회하지 않는다(사용량 조회가 쿼터를 쓰지 않게).
static MODEL_RAN: AtomicBool = AtomicBool::new(false);

/// 조회 한 번(`--version` 과 사용량 명령의 마감 합계). `cancel` 이 서거나 마감을 넘기면 CLI 트리를 죽이고 끝난다.
pub(crate) fn fetch(cancel: Arc<AtomicBool>) -> Result<Vec<UsageWindow>, Failure> {
    let deadline = Duration::from_secs(limits::get().usage_cli_deadline_secs);
    fetch_with(discover::locate, deadline, cancel, &MODEL_RAN)
}

pub(super) fn fetch_with(
    locate: impl Fn(&str) -> Option<PathBuf>,
    deadline: Duration,
    cancel: Arc<AtomicBool>,
    model_ran: &AtomicBool,
) -> Result<Vec<UsageWindow>, Failure> {
    if model_ran.load(Ordering::SeqCst) {
        return Err(Failure::ModelRan);
    }
    let program = locate(AGY.command).ok_or(Failure::Missing)?;
    let work = WorkDir::create().map_err(|e| Failure::Exec(e.kind()))?;
    let end = Instant::now() + deadline;
    let run = |args: &[&str]| run_once(&program, work.path(), args, end, &cancel);
    let version = run(&["--version"])?;
    let known = (version.code == Some(0))
        .then(|| version_of(&version.stdout))
        .flatten();
    let out = run(usage_args(known).ok_or(Failure::Outdated)?)?;
    let value: Value = serde_json::from_str(&out.stdout).map_err(|_| Failure::Unreadable)?;
    if ran_model(&value) {
        model_ran.store(true, Ordering::SeqCst);
        return Err(Failure::ModelRan);
    }
    parse(&value).ok_or(Failure::Unreadable)
}

fn run_once(
    program: &Path,
    cwd: &Path,
    args: &[&str],
    end: Instant,
    cancel: &Arc<AtomicBool>,
) -> Result<CliOutput, Failure> {
    let spec = ExecSpec {
        program: program.to_path_buf(),
        args: args.iter().map(OsString::from).collect(),
        stdin: None,
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: cwd.to_path_buf(),
        deadline: end.saturating_duration_since(Instant::now()),
        max_output: limits::get().usage_output_max_bytes,
        cancel: Some(Arc::clone(cancel)),
    };
    match exec::run(&spec) {
        ExecResult::Ran(o) if o.timed_out => Err(Failure::Timeout),
        ExecResult::Ran(o) if o.truncated => Err(Failure::TooLarge),
        ExecResult::Ran(o) => Ok(o.out),
        ExecResult::Cancelled => Err(Failure::Cancelled),
        ExecResult::NotFound => Err(Failure::Missing),
        ExecResult::Failed(e) => Err(Failure::Exec(e.kind())),
    }
}

/// 버전별 고정 인자. 모르는 버전·옛 버전이면 None(조회하지 않음).
fn usage_args(version: Option<Version>) -> Option<&'static [&'static str]> {
    match version? {
        v if v >= USAGE_SINCE => Some(&["usage", "--output-format", "json"]),
        v if v >= PROMPT_SINCE => Some(&["-p", "/usage"]),
        _ => None,
    }
}

/// `--version` 출력에서 처음 나오는 `<수>.<수>.<수>`.
fn version_of(text: &str) -> Option<Version> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .find_map(|piece| {
            let parts: Vec<u32> = piece
                .trim_matches('.')
                .split('.')
                .map(|p| p.parse().ok())
                .collect::<Option<_>>()?;
            match parts[..] {
                [major, minor, patch] => Some((major, minor, patch)),
                _ => None,
            }
        })
}

fn ran_model(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, v)| {
            (TURN_KEYS.contains(&key.as_str()) && v.as_f64().is_some_and(|n| n >= 1.0))
                || ran_model(v)
        }),
        Value::Array(items) => items.iter().any(ran_model),
        _ => false,
    }
}

/// Gemini 묶음의 창 목록. 같은 종류는 첫 건만. 쓸 수 있는 창이 없으면 None.
fn parse(value: &Value) -> Option<Vec<UsageWindow>> {
    let found = value
        .pointer("/command/data/groups")?
        .as_array()?
        .iter()
        .filter(|g| {
            g["name"]
                .as_str()
                .is_some_and(|n| n.to_lowercase().contains("gemini"))
        })
        .filter_map(|g| g["buckets"].as_array())
        .flatten()
        .filter_map(window);
    let mut windows: Vec<UsageWindow> = Vec::new();
    for w in found {
        if windows.iter().all(|seen| seen.kind != w.kind) {
            windows.push(w);
        }
    }
    (!windows.is_empty()).then_some(windows)
}

/// 꺼진 창, 모르는 window 값, 숫자가 아닌 남은 비율은 건너뛴다. 사용 % = 100 − 남은 비율×100.
fn window(bucket: &Value) -> Option<UsageWindow> {
    if bucket["disabled"].as_bool() == Some(true) {
        return None;
    }
    let kind = match bucket["window"].as_str()? {
        "5h" => WindowKind::FiveHour,
        "weekly" => WindowKind::Weekly,
        _ => return None,
    };
    let remaining = bucket["remaining_fraction"].as_f64()?;
    let resets_at = bucket["reset_time"]
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.with_timezone(&Utc));
    Some(UsageWindow {
        kind,
        used_percent: percent(&Value::from(100.0 - remaining * 100.0))?,
        resets_at,
    })
}

#[cfg(test)]
#[path = "agy_tests.rs"]
mod tests;
