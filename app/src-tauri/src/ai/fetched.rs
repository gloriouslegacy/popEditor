// ai fetched: 조회한 모델 ID 등록부(design/connect.md V-9 표현, spec F12 모델 목록·무결성).
// ModelChoice 가 &'static str 로 남도록 거른 ID 를 한 번만 고정(leak)한다. 고정 개수는 HTTP 연결별 상한의 합까지.
// HTTP 연결만 받는다 — CLI 연결의 모델은 argv 로 가므로 고정 목록만 허용한다.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use popeditor_core::limits;

use super::catalog;
use super::conn::{Conn, Group, Transport, CONNS};
use super::http::models::{self, ModelsFail};
use super::keys::{self, KeyState};

/// 조회 실패 종류(키·ID 원문 없음). 실패해도 그 연결의 마지막 조회값은 그대로 둔다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefreshFail {
    /// CLI·모르는 연결, 토큰 저장 전의 chatgpt(P21). 요청 0회.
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

#[derive(Default)]
struct State {
    interned: HashSet<&'static str>,
    lists: HashMap<&'static str, Vec<&'static str>>,
}

impl State {
    /// 모두 고정하거나 하나도 바꾸지 않는다.
    fn store(&mut self, conn: &'static str, ids: Vec<String>) -> Result<usize, RefreshFail> {
        let new = (ids.iter())
            .filter(|id| !self.interned.contains(id.as_str()))
            .count();
        if self.interned.len() + new > total_max() {
            return Err(RefreshFail::TooMany);
        }
        let list: Vec<_> = ids.into_iter().map(|id| self.intern(id)).collect();
        let n = list.len();
        self.lists.insert(conn, list);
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

fn max_items(id: &str) -> usize {
    let l = limits::get();
    match id {
        "openrouter" => l.open_router_model_list_max_items,
        _ => l.model_list_max_items,
    }
}

fn total_max() -> usize {
    (CONNS.iter())
        .filter(|c| c.transport == Transport::Http)
        .map(|c| max_items(c.id))
        .sum()
}

/// 그 연결의 등록된 조회 모델(이름순). CLI·모르는 연결은 빈 목록.
pub(crate) fn ids(id: &str) -> Vec<&'static str> {
    with(|s| s.lists.get(id).cloned().unwrap_or_default())
}

/// 원문 ID 목록을 걸러 그 연결 등록부를 바꾼다(조회 결과·마지막 조회값 파일 공용). 개수는 거르기 전 원소 수로 센다.
pub(crate) fn put(id: &str, raw: Vec<String>) -> Result<usize, RefreshFail> {
    let conn = http_conn(id).ok_or(RefreshFail::Unsupported)?;
    if raw.len() > max_items(conn.id) {
        return Err(RefreshFail::TooMany);
    }
    let ids = filter(conn.id, raw);
    with(|s| s.store(conn.id, ids))
}

/// 공통(ID 문자 규칙·`-` 시작 거부·중복 제거·이름순) + 연결별 계열 규칙.
fn filter(conn: &str, raw: Vec<String>) -> Vec<String> {
    let kept: BTreeSet<String> = (raw.into_iter())
        .filter(|id| catalog::valid_id(id) && !id.starts_with('-') && keep(conn, id))
        .collect();
    kept.into_iter().collect()
}

// chatgpt 의 거르기 규칙은 토큰 조회(P21)와 함께 정한다. 그 전에는 아무것도 남기지 않는다.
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
pub(crate) fn refresh(id: &str, cancel: &AtomicBool) -> Result<usize, RefreshFail> {
    let start = Instant::now();
    let result = refresh_with(id, cancel, stored_key, models::fetch);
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
        Group::Sub => return Err(unsupported("token login not available yet")),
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
