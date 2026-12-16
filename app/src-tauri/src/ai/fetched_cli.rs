use std::collections::HashSet;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use popeditor_core::limits;

use super::{put_listed, Fail, Listed, RefreshFail};
use crate::ai::exec::{self, ExecResult, ExecSpec};
use crate::ai::model::Effort;
use crate::ai::workdir::WorkDir;
use crate::ai::{agy, codex, AGY, CODEX};

const CLI_ID_MAX_CHARS: usize = 64;
const CLI_NAME_MAX_CHARS: usize = 80;
pub(super) const CLI_MAX_ITEMS: usize = 200;
/// agy 목록에서 보이는 id 머리와 빼는 낱말(spec F2 2026-12-17 사용자 확정). 빼는 낱말은 대소문자를 가리지 않는다.
const AGY_ID_PREFIX: &str = "gemini-";
const AGY_ID_SKIP: &str = "orchestrator";

/// CLI 출력에서 읽은 원문 (ID, 표시 이름, 지원 강도).
type Parsed = Vec<(String, String, Vec<Effort>)>;

/// 목록 명령이 있는 CLI 연결: 명령 이름·고정 인자·stdout 상한·출력 → 원문.
pub(super) struct CliList {
    pub(super) id: &'static str,
    command: &'static str,
    args: &'static [&'static str],
    max_output: usize,
    parse: fn(&str) -> Parsed,
    /// 연결별 id 규칙(CLI 조회·마지막 조회값 파일 공용). 200개 자르기 전에 적용해야 뒤쪽 줄이 남는다.
    pub(super) keep: fn(&str) -> bool,
    /// 거른 목록이 비어도 성공(등록부를 비움). 거짓이면 실패로 보고 등록부를 그대로 둔다.
    empty_ok: bool,
}

pub(super) fn cli_list(id: &str) -> Option<CliList> {
    let l = limits::get();
    match id {
        _ if id == AGY.id => Some(CliList {
            id: AGY.id,
            command: AGY.command,
            args: &agy::MODELS_ARGS,
            max_output: l.model_list_max_bytes,
            parse: |out| {
                (agy::models(out).into_iter())
                    .map(|(i, n)| (i, n, Vec::new()))
                    .collect()
            },
            keep: |i| i.starts_with(AGY_ID_PREFIX) && !i.to_ascii_lowercase().contains(AGY_ID_SKIP),
            empty_ok: true,
        }),
        _ if id == CODEX.id => Some(CliList {
            id: CODEX.id,
            command: CODEX.command,
            args: &codex::MODELS_ARGS,
            max_output: l.codex_model_list_max_bytes,
            parse: |out| codex::models(out, CLI_MAX_ITEMS * 2),
            keep: |_| true,
            empty_ok: false,
        }),
        _ => None,
    }
}

/// CLI 출력 순서 유지·중복은 첫 번째만. 이름이 있으면 1~80자·제어 문자와 양방향 제어·영폭·숨은 서식 문자 없음이어야
/// 그 줄을 받는다(보이는 글자와 다른 순서·숨은 글자로 다른 모델처럼 보이지 않게).
pub(super) fn cli_filter(raw: Vec<Listed>) -> Vec<Listed> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let valid = |id: &str| {
        (1..=CLI_ID_MAX_CHARS).contains(&id.len())
            && !id.starts_with('-')
            && id.chars().all(allowed)
    };
    let hidden = |c: char| {
        c.is_control()
            || matches!(
                c,
                '\u{00AD}'
                    | '\u{061C}'
                    | '\u{180E}'
                    | '\u{200B}'..='\u{200F}'
                    | '\u{2028}'..='\u{2029}'
                    | '\u{202A}'..='\u{202E}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{FEFF}'
                    | '\u{FFF9}'..='\u{FFFB}'
                    | '\u{E0000}'..='\u{E007F}'
            )
    };
    let named =
        |n: &str| (1..=CLI_NAME_MAX_CHARS).contains(&n.chars().count()) && !n.chars().any(hidden);
    let mut seen = HashSet::new();
    (raw.into_iter())
        .filter(|(id, n, _)| valid(id) && n.as_deref().is_none_or(named) && seen.insert(id.clone()))
        .take(CLI_MAX_ITEMS)
        .collect()
}

/// 목록 명령을 앱이 정한 고정 인자로 한 번 실행한다(stdin·키 env 없음, 마감·출력 상한, 상속 키 env 는 exec 가 지움).
/// 종료 0·마감 안·잘리지 않은 출력만 읽는다. 빈 목록은 `empty_ok` 면 성공(화면은 CLI 기본값만).
/// 취소 없이 마감만 본다(운영 호출부가 끊을 경로가 없어 조회 마감에 맡김).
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
        max_output: list.max_output,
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
    let raw = (raw.into_iter())
        .filter(|(i, ..)| (list.keep)(i))
        .map(|(i, n, e)| (i, Some(n), e));
    let raw = cli_filter(raw.collect());
    if raw.is_empty() && !list.empty_ok {
        return Err(fail(format!("received={received} kept=0")));
    }
    put_listed(list.id, raw).map_err(|kind| (kind, format!("received={received}")))
}

#[cfg(test)]
#[path = "fetched_cli_tests.rs"]
mod tests;
