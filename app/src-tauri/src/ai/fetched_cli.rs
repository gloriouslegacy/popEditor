use std::collections::HashSet;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use popeditor_core::limits;

use super::{put_named, Fail, Named, RefreshFail};
use crate::ai::exec::{self, ExecResult, ExecSpec};
use crate::ai::workdir::WorkDir;
use crate::ai::{agy, AGY};

const CLI_ID_MAX_CHARS: usize = 64;
const CLI_NAME_MAX_CHARS: usize = 80;
pub(super) const CLI_MAX_ITEMS: usize = 200;

/// 목록 명령이 있는 CLI 연결: 명령 이름·고정 인자·출력 → 원문 (ID, 표시 이름).
pub(super) struct CliList {
    pub(super) id: &'static str,
    command: &'static str,
    args: &'static [&'static str],
    parse: fn(&str) -> Vec<(String, String)>,
}

pub(super) fn cli_list(id: &str) -> Option<CliList> {
    (id == AGY.id).then_some(CliList {
        id: AGY.id,
        command: AGY.command,
        args: &agy::MODELS_ARGS,
        parse: agy::models,
    })
}

/// CLI 출력 순서 유지·중복은 첫 번째만. 이름이 있으면 1~80자·제어 문자 없음이어야 그 줄을 받는다.
pub(super) fn cli_filter(raw: Vec<Named>) -> Vec<Named> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let valid = |id: &str| {
        (1..=CLI_ID_MAX_CHARS).contains(&id.len())
            && !id.starts_with('-')
            && id.chars().all(allowed)
    };
    let named = |n: &str| {
        (1..=CLI_NAME_MAX_CHARS).contains(&n.chars().count()) && !n.chars().any(char::is_control)
    };
    let mut seen = HashSet::new();
    (raw.into_iter())
        .filter(|(id, n)| valid(id) && n.as_deref().is_none_or(named) && seen.insert(id.clone()))
        .take(CLI_MAX_ITEMS)
        .collect()
}

/// 목록 명령을 앱이 정한 고정 인자로 한 번 실행한다(stdin·키 env 없음, 마감·출력 상한, 상속 키 env 는 exec 가 지움).
/// 종료 0·마감 안·잘리지 않은 출력만 읽는다. 빈 목록도 성공(화면은 CLI 기본값만).
pub(super) fn refresh_cli(
    list: &CliList,
    locate: &dyn Fn(&str) -> Option<PathBuf>,
    deadline: Duration,
) -> Result<usize, Fail> {
    let fail = |why: String| (RefreshFail::Fetch, why);
    let program = locate(list.command).ok_or_else(|| fail("cli not found".to_owned()))?;
    let work = WorkDir::create().map_err(|e| fail(format!("work dir kind={:?}", e.kind())))?;
    let spec = ExecSpec {
        program,
        args: list.args.iter().map(OsString::from).collect(),
        stdin: None,
        env_set: Vec::new(),
        env_remove: Vec::new(),
        cwd: work.path().to_path_buf(),
        deadline,
        max_output: limits::get().model_list_max_bytes,
        cancel: None,
    };
    let stdout = match exec::run(&spec) {
        ExecResult::Ran(o) if o.out.code == Some(0) && !o.timed_out && !o.truncated => {
            Ok(o.out.stdout)
        }
        ExecResult::Ran(o) => Err(format!(
            "exit={:?} timed_out={} truncated={}",
            o.out.code, o.timed_out, o.truncated
        )),
        ExecResult::Cancelled => Err("cancelled".to_owned()),
        ExecResult::NotFound => Err("cli not found".to_owned()),
        ExecResult::Failed(e) => Err(format!("exec kind={:?}", e.kind())),
    };
    let raw = (list.parse)(&stdout.map_err(fail)?);
    let received = raw.len();
    let raw = raw.into_iter().map(|(i, n)| (i, Some(n))).collect();
    put_named(list.id, raw).map_err(|kind| (kind, format!("received={received}")))
}

#[cfg(test)]
#[path = "fetched_cli_tests.rs"]
mod tests;
