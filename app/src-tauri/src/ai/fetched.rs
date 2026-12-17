// ai fetched: 조회한 모델 ID 등록부(design/connect.md V-9 표현, spec F12 모델 목록·무결성).
// ModelChoice 가 &'static str 로 남도록 거른 ID 를 한 번만 고정(leak)한다. 고정 개수는 연결별 상한의 합까지.
// HTTP 연결과 목록 명령이 있는 CLI 연결(agy 2026-12-16·codex 2026-12-17, spec F2)만 받는다. CLI 연결의 ID 는
// argv 로 가므로 `[A-Za-z0-9._-]` 1~64자·`-` 시작 거부로 걸러 옵션으로 읽힐 수 없게 한다. 표시 이름은 1~80자·제어 문자 없음.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use popeditor_core::limits;

use super::agy_split::{split, Base};
use super::catalog;
use super::conn::{Conn, Group, Transport, CONNS};
use super::discover;
use super::http::models::{self, ModelsFail};
use super::keys::{self, KeyState};
use super::model::Effort;
use cli::{cli_filter, cli_list, refresh_cli, CLI_MAX_ITEMS};

#[path = "fetched_cli.rs"]
mod cli;

/// 조회 실패 종류(키·ID 원문 없음). 실패해도 그 연결의 마지막 조회값은 그대로 둔다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefreshFail {
    /// 등록부가 없는 연결(claude·모르는 id). 요청 0회.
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

/// `Named` 에 CLI 가 준 지원 강도를 더한 것(없으면 빈 목록).
type Listed = (String, Option<String>, Vec<Effort>);

#[derive(Default)]
struct State {
    interned: HashSet<&'static str>,
    lists: HashMap<&'static str, Vec<&'static str>>,
    /// 연결 → ID → 표시 이름. 화면 글이라 고정하지 않는다.
    names: HashMap<&'static str, BTreeMap<&'static str, String>>,
    /// 연결 → ID → 지원 강도(CLI 가 준 것이 있는 모델만).
    efforts: HashMap<&'static str, BTreeMap<&'static str, Vec<Effort>>>,
}

impl State {
    /// 모두 고정하거나 하나도 바꾸지 않는다.
    fn store(&mut self, conn: &'static str, entries: Vec<Listed>) -> Result<usize, RefreshFail> {
        let new = (entries.iter())
            .filter(|(id, ..)| !self.interned.contains(id.as_str()))
            .count();
        if self.interned.len() + new > total_max() {
            return Err(RefreshFail::TooMany);
        }
        let mut names = BTreeMap::new();
        let mut efforts = BTreeMap::new();
        let mut list = Vec::with_capacity(entries.len());
        for (id, name, levels) in entries {
            let id = self.intern(id);
            list.push(id);
            names.extend(name.map(|n| (id, n)));
            if !levels.is_empty() {
                efforts.insert(id, levels);
            }
        }
        let n = list.len();
        self.lists.insert(conn, list);
        self.names.insert(conn, names);
        self.efforts.insert(conn, efforts);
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

/// 나눠 보이는 연결(spec F18 'Antigravity 나누기'): 등록부엔 CLI id 그대로 두고 읽을 때 바탕으로 묶는다.
const SPLIT: &str = "agy";

/// 나눠 보이는 연결이면 등록부 목록을 바탕으로 묶은 것. 이름 없는 id 는 빈 이름(빈 바탕 이름은 `names` 가 뺀다).
fn bases<'n>(s: &'n State, id: &str) -> Option<Vec<Base<'static, 'n>>> {
    if id != SPLIT {
        return None;
    }
    let names = s.names.get(id);
    let rows: Vec<_> = (s.lists.get(id).into_iter().flatten())
        .map(|&i| (i, names.and_then(|n| n.get(i)).map_or("", String::as_str)))
        .collect();
    Some(split(&rows))
}

/// 그 연결의 등록된 조회 모델(HTTP 이름순, CLI 는 CLI 출력 순서, agy 는 바탕). 등록부가 없는 연결은 빈 목록.
pub(crate) fn ids(id: &str) -> Vec<&'static str> {
    with(|s| match bases(s, id) {
        Some(b) => b.iter().map(|b| b.base).collect(),
        None => s.lists.get(id).cloned().unwrap_or_default(),
    })
}

/// 그 연결의 조회 모델 ID(agy 는 바탕) → 표시 이름(CLI 가 준 것만, HTTP 연결은 빈 맵).
pub(crate) fn names(id: &str) -> BTreeMap<&'static str, String> {
    with(|s| match bases(s, id) {
        Some(b) => (b.into_iter())
            .filter(|b| !b.label.is_empty())
            .map(|b| (b.base, b.label.to_owned()))
            .collect(),
        None => s.names.get(id).cloned().unwrap_or_default(),
    })
}

/// 그 연결의 조회 모델 ID(agy 는 바탕) → 지원 강도(CLI 가 준 것만, 빈 목록인 모델과 HTTP 연결은 빠짐).
pub(crate) fn efforts(id: &str) -> BTreeMap<&'static str, Vec<Effort>> {
    with(|s| match bases(s, id) {
        Some(b) => (b.into_iter())
            .filter(|b| !b.efforts.is_empty())
            .map(|b| (b.base, b.efforts.iter().map(|&(e, _)| e).collect()))
            .collect(),
        None => s.efforts.get(id).cloned().unwrap_or_default(),
    })
}

/// 바탕·강도 → 원래 CLI id(`fetched` 거르기 통과분, 실행 인자로 감). 그 바탕·강도가 없거나 나눠 보이지 않는 연결은 None.
pub(crate) fn cli_id(conn: &str, base: &str, effort: Option<Effort>) -> Option<&'static str> {
    with(|s| {
        bases(s, conn)?
            .iter()
            .find(|b| b.base == base)?
            .cli_id(effort)
    })
}

/// 등록부에 둔 그대로의 ID·표시 이름(마지막 조회값 파일용 — agy 도 CLI id 그대로 두고 읽을 때 다시 나눈다).
pub(crate) fn stored(id: &str) -> (Vec<&'static str>, BTreeMap<&'static str, String>) {
    with(|s| {
        let list = s.lists.get(id).cloned().unwrap_or_default();
        (list, s.names.get(id).cloned().unwrap_or_default())
    })
}

/// 원문 ID 목록을 걸러 그 연결 등록부를 바꾼다(조회 결과·마지막 조회값 파일 공용). HTTP 는 거르기 전 원소 수가
/// 상한을 넘으면 거부, CLI 는 규칙 밖 줄을 버리고 앞에서 200개까지(spec F2).
pub(crate) fn put(id: &str, raw: Vec<String>) -> Result<usize, RefreshFail> {
    put_named(id, raw.into_iter().map(|i| (i, None)).collect())
}

/// `put` 과 같되 표시 이름을 함께 둔다(CLI 연결만 이름을 남기고 HTTP 연결은 버린다).
pub(crate) fn put_named(id: &str, raw: Vec<Named>) -> Result<usize, RefreshFail> {
    put_listed(
        id,
        raw.into_iter().map(|(i, n)| (i, n, Vec::new())).collect(),
    )
}

/// `put_named` 과 같되 지원 강도를 함께 둔다(CLI 연결만 남기고 HTTP 연결은 버린다).
fn put_listed(id: &str, raw: Vec<Listed>) -> Result<usize, RefreshFail> {
    if let Some(list) = cli_list(id) {
        let raw = raw.into_iter().filter(|(i, ..)| (list.keep)(i)).collect();
        return with(|s| s.store(list.id, cli_filter(raw)));
    }
    let conn = http_conn(id).ok_or(RefreshFail::Unsupported)?;
    if raw.len() > max_items(conn.id) {
        return Err(RefreshFail::TooMany);
    }
    let ids = filter(conn.id, raw.into_iter().map(|(i, ..)| i).collect());
    with(|s| {
        s.store(
            conn.id,
            ids.into_iter().map(|i| (i, None, Vec::new())).collect(),
        )
    })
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
/// CLI 연결은 목록 명령 실행(마감만 보고 `cancel` 은 HTTP 조회에만 쓴다).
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
