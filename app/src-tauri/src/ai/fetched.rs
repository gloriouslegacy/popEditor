// ai fetched: 조회한 모델 ID 등록부(design/connect.md V-9 표현, spec F12 모델 목록·무결성).
// ModelChoice 가 &'static str 로 남도록 거른 ID 를 한 번만 고정(leak)한다. 고정 개수는 연결별 상한의 합까지.
// HTTP 연결과 목록 명령이 있는 CLI 연결(agy, spec F2 2026-12-16)만 받는다. CLI 연결의 ID 는 argv 로 가므로
// `[A-Za-z0-9._-]` 1~64자·`-` 시작 거부로 걸러 옵션으로 읽힐 수 없게 한다. 표시 이름은 1~80자·제어 문자 없음.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use popeditor_core::limits;

use super::catalog;
use super::conn::{Conn, Group, Transport, CONNS};
use super::exec::{self, ExecResult, ExecSpec};
use super::http::models::{self, ModelsFail};
use super::keys::{self, KeyState};
use super::workdir::WorkDir;
use super::{agy, discover, AGY};

const CLI_ID_MAX_CHARS: usize = 64;
const CLI_NAME_MAX_CHARS: usize = 80;
const CLI_MAX_ITEMS: usize = 200;

/// 조회 실패 종류(키·ID 원문 없음). 실패해도 그 연결의 마지막 조회값은 그대로 둔다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefreshFail {
    /// 등록부가 없는 연결(claude·codex·모르는 id). 요청 0회.
    Unsupported,
    /// 저장한 키 없음. 요청 0회.
    NoKey,
    /// 키 저장소 잠김. 요청 0회.
    Locked,
    /// 키 저장소 읽기 실패. 요청 0회.
    KeyRead,
    /// 목록 조회 실패.
    Fetch,
    /// 연결별 목록 개수 상한 또는 고정 개수 상한 초과.
    TooMany,
}

/// 사유는 로그 전용(키·ID 원문 없음).
type Fail = (RefreshFail, String);
type LoadKey = fn(&str) -> Result<String, Fail>;
type Fetch = fn(&'static Conn, &str, &AtomicBool) -> Result<Vec<String>, ModelsFail>;

const OPENAI_SKIP: [&str; 8] = [
    "audio",
    "realtime",
    "tts",
    "transcribe",
    "image",
    "embedding",
    "moderation",
    "search",
];

/// ID 와 CLI 가 준 표시 이름(없으면 화면이 ID 를 쓴다).
pub(crate) type Named = (String, Option<String>);

#[derive(Default)]
struct State {
    interned: HashSet<&'static str>,
    lists: HashMap<&'static str, Vec<&'static str>>,
    /// 연결 → ID → 표시 이름. 화면 글이라 고정하지 않는다.
    names: HashMap<&'static str, BTreeMap<&'static str, String>>,
}

impl State {
    /// 모두 고정하거나 하나도 바꾸지 않는다.
    fn store(&mut self, conn: &'static str, entries: Vec<Named>) -> Result<usize, RefreshFail> {
        let new = (entries.iter())
            .filter(|(id, _)| !self.interned.contains(id.as_str()))
            .count();
        if self.interned.len() + new > total_max() {
            return Err(RefreshFail::TooMany);
        }
        let mut names = BTreeMap::new();
        let mut list = Vec::with_capacity(entries.len());
        for (id, name) in entries {
            let id = self.intern(id);
            list.push(id);
            names.extend(name.map(|n| (id, n)));
        }
        let n = list.len();
        self.lists.insert(conn, list);
        self.names.insert(conn, names);
        Ok(n)
    }

    fn intern(&mut self, id: String) -> &'static str {
        if let Some(&s) = self.interned.get(id.as_str()) {
            return s;
        }
        let s: &'static str = Box::leak(id.into_boxed_str());
        self.interned.insert(s);
        s
    }
}

#[cfg(not(test))]
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    use std::sync::{LazyLock, Mutex, PoisonError};
    static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);
    f(&mut STATE.lock().unwrap_or_else(PoisonError::into_inner))
}

/// 테스트는 스레드마다 등록부를 따로 둔다(병렬 테스트끼리 간섭하지 않게).
#[cfg(test)]
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    thread_local! {
        static STATE: std::cell::RefCell<State> = std::cell::RefCell::default();
    }
    STATE.with_borrow_mut(f)
}

fn http_conn(id: &str) -> Option<&'static Conn> {
    (CONNS.iter()).find(|c| c.id == id && c.transport == Transport::Http)
}

/// 목록 명령이 있는 CLI 연결: 명령 이름·고정 인자·출력 → 원문 (ID, 표시 이름).
struct CliList {
    id: &'static str,
    command: &'static str,
    args: &'static [&'static str],
    parse: fn(&str) -> Vec<(String, String)>,
}

fn cli_list(id: &str) -> Option<CliList> {
    (id == AGY.id).then_some(CliList {
        id: AGY.id,
        command: AGY.command,
        args: &agy::MODELS_ARGS,
        parse: agy::models,
    })
}

/// 등록부를 가지는 연결인가(HTTP 연결 + 목록 명령이 있는 CLI 연결).
pub(crate) fn listed(id: &str) -> bool {
    http_conn(id).is_some() || cli_list(id).is_some()
}

fn max_items(id: &str) -> usize {
    let l = limits::get();
    match id {
        "openrouter" => l.open_router_model_list_max_items,
        _ if cli_list(id).is_some() => CLI_MAX_ITEMS,
        _ => l.model_list_max_items,
    }
}

fn total_max() -> usize {
    (CONNS.iter())
        .filter(|c| listed(c.id))
        .map(|c| max_items(c.id))
        .sum()
}

/// 그 연결의 등록된 조회 모델(HTTP 이름순, CLI 는 CLI 출력 순서). 등록부가 없는 연결은 빈 목록.
pub(crate) fn ids(id: &str) -> Vec<&'static str> {
    with(|s| s.lists.get(id).cloned().unwrap_or_default())
}

/// 그 연결의 조회 모델 ID → 표시 이름(CLI 가 준 것만, HTTP 연결은 빈 맵).
pub(crate) fn names(id: &str) -> BTreeMap<&'static str, String> {
    with(|s| s.names.get(id).cloned().unwrap_or_default())
}

/// 원문 ID 목록을 걸러 그 연결 등록부를 바꾼다(조회 결과·마지막 조회값 파일 공용). HTTP 는 거르기 전 원소 수가
/// 상한을 넘으면 거부, CLI 는 규칙 밖 줄을 버리고 앞에서 200개까지(spec F2).
pub(crate) fn put(id: &str, raw: Vec<String>) -> Result<usize, RefreshFail> {
    put_named(id, raw.into_iter().map(|i| (i, None)).collect())
}

/// `put` 과 같되 표시 이름을 함께 둔다(CLI 연결만 이름을 남기고 HTTP 연결은 버린다).
pub(crate) fn put_named(id: &str, raw: Vec<Named>) -> Result<usize, RefreshFail> {
    if let Some(list) = cli_list(id) {
        return with(|s| s.store(list.id, cli_filter(raw)));
    }
    let conn = http_conn(id).ok_or(RefreshFail::Unsupported)?;
    if raw.len() > max_items(conn.id) {
        return Err(RefreshFail::TooMany);
    }
    let ids = filter(conn.id, raw.into_iter().map(|(i, _)| i).collect());
    with(|s| s.store(conn.id, ids.into_iter().map(|i| (i, None)).collect()))
}

/// CLI 출력 순서 유지·중복은 첫 번째만. 이름이 있으면 1~80자·제어 문자 없음이어야 그 줄을 받는다.
fn cli_filter(raw: Vec<Named>) -> Vec<Named> {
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

/// 공통(ID 문자 규칙·`-` 시작 거부·중복 제거·이름순) + 연결별 계열 규칙.
fn filter(conn: &str, raw: Vec<String>) -> Vec<String> {
    let kept: BTreeSet<String> = (raw.into_iter())
        .filter(|id| catalog::valid_id(id) && !id.starts_with('-') && keep(conn, id))
        .collect();
    kept.into_iter().collect()
}

fn keep(conn: &str, id: &str) -> bool {
    match conn {
        "anthropic" => id.starts_with("claude-"),
        "openai" => {
            let o_digit =
                (id.strip_prefix('o')).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
            (id.starts_with("gpt-") || o_digit) && !OPENAI_SKIP.iter().any(|w| id.contains(w))
        }
        // gemini 방언이 URL 경로에 넣을 수 있는 문자만(P10).
        "google" => {
            let allowed = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
            id.starts_with("gemini-") && id.chars().all(allowed)
        }
        "openrouter" => catalog::models("openrouter").iter().any(|m| m.id == id),
        _ => false,
    }
}

/// 그 연결의 모델 목록을 조회해 등록부를 바꾼다. 결과 한 줄을 남기고, 실패면 등록부를 그대로 둔다.
/// CLI 연결은 목록 명령 실행(취소 없이 마감만 — `cancel` 은 HTTP 조회만 본다).
pub(crate) fn refresh(id: &str, cancel: &AtomicBool) -> Result<usize, RefreshFail> {
    let start = Instant::now();
    let result = match cli_list(id) {
        Some(list) => {
            let deadline = Duration::from_secs(limits::get().model_list_deadline_secs);
            refresh_cli(&list, &discover::locate, deadline)
        }
        None => refresh_with(id, cancel, stored_key, models::fetch),
    };
    let ms = start.elapsed().as_millis();
    match &result {
        Ok(n) => {
            log::info!(target: "ai", "model list refreshed conn={id:?} ids={n} elapsed_ms={ms}")
        }
        Err((
            kind @ (RefreshFail::Unsupported | RefreshFail::NoKey | RefreshFail::Locked),
            why,
        )) => {
            log::info!(target: "ai", "model list skipped conn={id:?} reason={kind:?} cause={why}")
        }
        Err((kind, why)) => log::warn!(
            target: "ai",
            "model list kept last values conn={id:?} fail={kind:?} cause={why} elapsed_ms={ms}"
        ),
    }
    result.map_err(|(kind, _)| kind)
}

fn refresh_with(
    id: &str,
    cancel: &AtomicBool,
    load_key: LoadKey,
    fetch: Fetch,
) -> Result<usize, Fail> {
    let unsupported = |why: &str| (RefreshFail::Unsupported, why.to_owned());
    let conn = http_conn(id).ok_or_else(|| unsupported("not an http connection"))?;
    let key = match conn.group {
        Group::Key => load_key(id)?,
        // openrouter 목록은 공개라 키 없이 조회한다.
        Group::Free => String::new(),
        Group::Sub => return Err(unsupported("subscription has no model list")),
    };
    let raw = fetch(conn, &key, cancel).map_err(|e| (RefreshFail::Fetch, format!("{e:?}")))?;
    let received = raw.len();
    put(id, raw).map_err(|kind| (kind, format!("received={received}")))
}

/// 목록 명령을 앱이 정한 고정 인자로 한 번 실행한다(stdin·키 env 없음, 마감·출력 상한, 상속 키 env 는 exec 가 지움).
/// 종료 0·마감 안·잘리지 않은 출력만 읽는다. 빈 목록도 성공(화면은 CLI 기본값만).
fn refresh_cli(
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

/// 잠금 해제 창을 띄우지 않게 상태를 먼저 본다(없음·잠김은 요청 전에 끝냄).
fn stored_key(id: &str) -> Result<String, Fail> {
    let read = |e: crate::error::AppError| (RefreshFail::KeyRead, e.for_log().to_string());
    let missing = || (RefreshFail::NoKey, "key missing".to_owned());
    match keys::status(id).map_err(read)? {
        KeyState::Missing => Err(missing()),
        KeyState::Locked => Err((RefreshFail::Locked, "key store locked".to_owned())),
        KeyState::Readable => keys::load(id).map_err(read)?.ok_or_else(missing),
    }
}

#[cfg(test)]
#[path = "fetched_tests.rs"]
mod tests;
