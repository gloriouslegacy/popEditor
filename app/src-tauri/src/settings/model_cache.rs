// settings::model_cache: 마지막 조회 모델 목록 `models-cache.json`(design/connect.md V-9, spec F12 모델 목록 줄).
// 형식 `{v:1, lists:{<연결>:{at, ids:[..], names?:{<id>:<표시 이름>}}}}`(names 는 CLI 가 준 이름이 있는 연결만, 칸 추가라
// 버전 그대로 — 옛 꼴은 이름 없이 읽힘). 버려도 되는 파일이라 손상·크기 초과는 지우고 고정 목록으로 간다.
// settings.json 보다 먼저 등록부에 넣어야 읽기 정규화가 조회 모델을 기본값으로 바꾸지 않는다.
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use chrono::{SecondsFormat, Utc};
use popeditor_core::limits;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::ai::fetched;
use crate::storage;

const FILE: &str = "models-cache.json";
const VERSION: u64 = 1;

/// save 의 읽기~쓰기와 load 의 읽기~삭제를 직렬화한다(동시 저장이 서로의 연결 칸을 지우거나 방금 쓴 파일을 지우지 않게).
static WRITE: Mutex<()> = Mutex::new(());

enum Cached {
    Missing,
    /// 손상·크기 초과 → 지워도 된다. 사유에 파일 내용 없음.
    Broken(String),
    /// 모르는 v·일반 파일 아님·읽기 실패 → 파일을 그대로 둔다.
    Kept(String),
    Lists(Map<String, Value>),
}

#[derive(Deserialize)]
struct Entry {
    ids: Vec<String>,
    #[serde(default)]
    names: HashMap<String, String>,
}

fn read(dir: &Path) -> Cached {
    let max = limits::get().models_cache_max_bytes;
    let path = dir.join(FILE);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Cached::Missing,
        Ok(meta) if !meta.is_file() => {
            return Cached::Kept(format!("not a regular file type={:?}", meta.file_type()))
        }
        _ => {}
    }
    let mut bytes = Vec::new();
    let opened = fs::File::open(&path).and_then(|f| f.take(max as u64 + 1).read_to_end(&mut bytes));
    match opened {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Cached::Missing,
        Err(e) => return Cached::Kept(format!("read kind={:?} err={e}", e.kind())),
        Ok(_) if bytes.len() > max => return Cached::Broken(format!("larger than {max} bytes")),
        Ok(_) => {}
    }
    let mut root: Value = match serde_json::from_slice(&bytes) {
        Ok(root) => root,
        Err(e) => {
            let at = format!("line={} column={}", e.line(), e.column());
            return Cached::Broken(format!("json {:?} {at}", e.classify()));
        }
    };
    let v = match root.get("v") {
        Some(Value::Number(v)) => v.clone(),
        _ => return Cached::Broken("v missing or not a number".to_owned()),
    };
    if v.as_u64() != Some(VERSION) {
        return Cached::Kept(format!("version={v}"));
    }
    match root.get_mut("lists").map(Value::take) {
        Some(Value::Object(lists)) => Cached::Lists(lists),
        _ => Cached::Broken("lists not an object".to_owned()),
    }
}

/// 연결마다 등록부에 넣는다(조회 결과와 같은 `fetched` 거르기 — ID·표시 이름 규칙 밖 줄은 버림). 모르는 연결·
/// 등록부가 없는 연결(claude·codex)·모양이 틀리거나 개수 상한에 걸린 칸은 그 연결만 건너뛴다.
/// 읽기만 한다 — 손상·크기 초과 파일을 지우는 것 말고는 파일을 쓰지 않는다.
pub(super) fn load(dir: &Path) {
    let _write = WRITE.lock().unwrap_or_else(PoisonError::into_inner);
    let lists = match read(dir) {
        Cached::Missing => return,
        Cached::Lists(lists) => lists,
        Cached::Broken(why) => return discard(dir, &why),
        Cached::Kept(why) => {
            log::warn!(target: "settings", "models cache ignored, using fixed lists, file kept path={FILE} why={why}");
            return;
        }
    };
    let (mut conns, mut ids, mut skipped) = (0, 0, 0);
    for (id, entry) in lists {
        let entry = serde_json::from_value::<Entry>(entry).ok();
        let named = |Entry { ids, mut names }| {
            (ids.into_iter())
                .map(|i| {
                    let name = names.remove(&i);
                    (i, name)
                })
                .collect()
        };
        match entry.and_then(|e| fetched::put_named(&id, named(e)).ok()) {
            Some(n) => (conns, ids) = (conns + 1, ids + n),
            None => skipped += 1,
        }
    }
    let level = if skipped > 0 {
        log::Level::Warn
    } else {
        log::Level::Debug
    };
    log::log!(target: "settings", level, "models cache loaded path={FILE} conns={conns} ids={ids} skipped={skipped}");
}

fn discard(dir: &Path, why: &str) {
    match fs::remove_file(dir.join(FILE)) {
        Ok(()) => {
            log::warn!(target: "settings", "models cache broken, removed, using fixed lists path={FILE} why={why}")
        }
        Err(e) => log::warn!(
            target: "settings",
            "models cache broken, remove failed, using fixed lists path={FILE} why={why} kind={:?} err={e}",
            e.kind()
        ),
    }
}

/// 그 연결의 현재 등록부 목록을 지금 시각과 함께 남기고 다른 연결 칸은 그대로 둔다.
/// 실패는 WARN 만 — 호출자에게 오류를 내지 않고, 이번 세션의 등록부 값은 그대로다.
pub(super) fn save(dir: &Path, conn: &str) {
    let _write = WRITE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut lists = match read(dir) {
        Cached::Lists(lists) => lists,
        Cached::Missing | Cached::Broken(_) => Map::new(),
        Cached::Kept(why) => {
            log::warn!(target: "settings", "models cache not saved, existing file kept conn={conn:?} path={FILE} why={why}");
            return;
        }
    };
    let ids = fetched::ids(conn);
    let n = ids.len();
    let at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    let mut entry = json!({ "at": at, "ids": ids });
    let names = fetched::names(conn);
    if !names.is_empty() {
        entry["names"] = json!(names);
    }
    lists.insert(conn.to_owned(), entry);
    let bytes = serde_json::to_vec(&json!({ "v": VERSION, "lists": lists }))
        .expect("JSON values serialize");
    let max = limits::get().models_cache_max_bytes;
    if bytes.len() > max {
        log::warn!(target: "settings", "models cache not saved, larger than {max} bytes, kept in memory only conn={conn:?} ids={n} bytes={} path={FILE}", bytes.len());
        return;
    }
    match storage::write_atomic(&dir.join(FILE), &bytes) {
        Ok(()) => {
            log::debug!(target: "settings", "models cache saved conn={conn:?} ids={n} bytes={} path={FILE}", bytes.len())
        }
        Err(e) => log::warn!(
            target: "settings",
            "models cache save failed, kept in memory only conn={conn:?} path={FILE} kind={:?} err={e}",
            e.kind()
        ),
    }
}

#[cfg(test)]
#[path = "model_cache_tests.rs"]
mod tests;
