// settings::store: `settings.json` 읽기·원자적 쓰기·정규화(spec F2·F12, design/connect.md V-3).
// 형식 formatVersion 2 `{ai:{order,disabled,models,chatgpt, 사용량 네 칸(usage_prefs.rs)}, general}` — **되돌리기 어려움**, 모양을 바꾸면 버전을 올린다.
// 읽기는 칸마다 관용(깨진 JSON 만 손상), v1 은 migrate 로 옮겨 읽고 다시 쓰지 않는다.
// 파일 쓰기는 storage::write_atomic 만. 연결 id 는 ai::conn 표.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::commands::usage_prefs;
use super::general::{self, General};
use super::{migrate, Chatgpt, ModelPref, Prefs, UsagePrefs};
use crate::ai::conn::{Group, CONNS};
use crate::ai::model::ModelChoice;
use crate::error::{AppError, ErrorCode};
use crate::storage;

pub(super) const FILE: &str = "settings.json";
/// 손상 원본을 옮겨 두는 이름(이미 있으면 덮어씀).
const CORRUPT_FILE: &str = "settings.json.corrupt";
/// v1 원본을 첫 v2 저장 직전에 남기는 이름(D5, 옛 판으로 돌아갈 때 되돌림).
const BAK_FILE: &str = "settings.json.bak";
const FORMAT_VERSION: u64 = 2;
/// 이보다 큰 파일은 해석하지 않고 손상 취급.
const MAX_FILE_BYTES: u64 = 64 * 1024;
/// 손상 사유 상한(문자). serde 오류에 섞인 파일 내용이 로그에 길게 남지 않도록.
const MAX_REASON_CHARS: usize = 200;
const HOST_PREFIX: &str = "urn:uuid:";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileOut<'a> {
    format_version: u64,
    ai: AiOut<'a>,
    general: &'a General,
}

#[derive(Serialize)]
struct AiOut<'a> {
    order: &'a [String],
    disabled: &'a [String],
    models: &'a BTreeMap<String, ModelPref>,
    chatgpt: &'a Chatgpt,
    #[serde(flatten)]
    usage: &'a UsagePrefs,
}

enum Unreadable {
    Newer(u64),
    Corrupt(String),
}

/// (정규화한 값, 저장 가능 여부, v1 원본 바이트). 없음 → 기본값·저장 가능. 손상 → `.corrupt` 로 옮긴 뒤 기본값
/// (옮기기 실패면 저장 불가). 더 새 형식·읽기 실패 → 기본값·저장 불가(원본을 덮어쓰지 않음).
/// 저장된 값을 못 읽은 기본값은 `lost_defaults`. 손상 뒤 저장 없이 다시 켠 경우(`.corrupt` 만 있음)도 같다.
pub(super) fn read(dir: &Path) -> (Prefs, bool, Option<Vec<u8>>) {
    let path = dir.join(FILE);
    let bytes = match read_capped(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let lost = dir.join(CORRUPT_FILE).exists();
            return (if lost { lost_defaults() } else { defaults() }, true, None);
        }
        Err(e) => {
            log::warn!(target: "settings", "settings read failed, using defaults, saving disabled path={FILE} kind={:?} err={e}", e.kind());
            return (lost_defaults(), false, None);
        }
    };
    match parse(&bytes) {
        Ok((prefs, version)) => {
            log::debug!(target: "settings", "settings loaded path={FILE} bytes={} formatVersion={version}", bytes.len());
            (prefs, true, (version == 1).then_some(bytes))
        }
        Err(Unreadable::Newer(v)) => {
            log::warn!(target: "settings", "settings format newer than app, using defaults, saving disabled path={FILE} formatVersion={v}");
            (lost_defaults(), false, None)
        }
        Err(Unreadable::Corrupt(err)) => (lost_defaults(), backup(dir, &err), None),
    }
}

/// 상한 + 1 바이트까지만 읽는다(넘으면 parse 가 손상으로 본다).
fn read_capped(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// (정규화한 값, 읽은 formatVersion). 버전만 먼저 본다 — 더 새 형식은 모양이 달라도 손상으로 보지 않는다.
fn parse(bytes: &[u8]) -> Result<(Prefs, u64), Unreadable> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(corrupt(format!("larger than {MAX_FILE_BYTES} bytes")));
    }
    let root: Value = serde_json::from_slice(bytes).map_err(|e| corrupt(e.to_string()))?;
    match root.get("formatVersion").and_then(Value::as_u64) {
        Some(1) => {
            let (v2, unknown) = migrate::v1_to_v2(&root);
            for id in unknown {
                log::warn!(target: "settings", "settings migrate unknown auth id={id:?}");
            }
            Ok((from_v2(&v2), 1))
        }
        Some(FORMAT_VERSION) => Ok((from_v2(&root), FORMAT_VERSION)),
        Some(v) if v > FORMAT_VERSION => Err(Unreadable::Newer(v)),
        v => Err(corrupt(format!("formatVersion={v:?}"))),
    }
}

/// v2 값을 칸마다 읽는다(자료형이 다른 칸은 빈 값 → 정규화가 기본으로 채움).
fn from_v2(root: &Value) -> Prefs {
    let ai = &root["ai"];
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let models = (ai["models"].as_object().into_iter().flatten())
        .map(|(id, m)| {
            let (model, effort) = (text(&m["model"]), text(&m["effort"]));
            (id.clone(), ModelPref { model, effort })
        })
        .collect();
    normalize(Prefs {
        order: strings(&ai["order"]),
        disabled: strings(&ai["disabled"]),
        models,
        chatgpt: chatgpt(&ai["chatgpt"]),
        usage: usage_prefs::from_value(ai),
        general: general::from_value(&root["general"]),
    })
}

fn strings(v: &Value) -> Vec<String> {
    (v.as_array().into_iter().flatten())
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}

/// hostId 가 없거나 null 이면 새로 만들고(처음 만들 때·지난번 난수 실패), 형식이 틀리면 새로 만들고 WARN.
fn chatgpt(v: &Value) -> Chatgpt {
    let host_id = match v.get("hostId") {
        Some(Value::String(s)) if is_host_id(s) => Some(s.clone()),
        None | Some(Value::Null) => new_host_id(getrandom::fill),
        Some(_) => {
            log::warn!(target: "settings", "settings chatgpt hostId invalid, new id made");
            new_host_id(getrandom::fill)
        }
    };
    Chatgpt {
        client_id: v["clientId"].as_str().map(str::to_owned),
        host_id,
        notice_seen: v["noticeSeen"].as_bool().unwrap_or(false),
    }
}

fn is_host_id(s: &str) -> bool {
    let ok = |(i, c): (usize, char)| match i {
        8 | 13 | 18 | 23 => c == '-',
        _ => c.is_ascii_hexdigit(),
    };
    s.strip_prefix(HOST_PREFIX)
        .is_some_and(|u| u.len() == 36 && u.char_indices().all(ok))
}

/// `urn:uuid:` + 무작위 UUID(v4). 기기 식별 정보 없음. 난수 실패면 None(로드에서 패닉하지 않음, 메인 결정 2026-12-10).
fn new_host_id(fill: impl FnOnce(&mut [u8]) -> Result<(), getrandom::Error>) -> Option<String> {
    let mut b = [0u8; 16];
    if let Err(e) = fill(&mut b) {
        log::warn!(target: "settings", "settings hostId random failed, left empty err={e}");
        return None;
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let mut id = String::from(HOST_PREFIX);
    for (i, x) in b.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            id.push('-');
        }
        id.push_str(&format!("{x:02x}"));
    }
    Some(id)
}

/// 사유를 MAX_REASON_CHARS 문자에서 자른다(char 단위라 경계 안전).
fn corrupt(reason: String) -> Unreadable {
    Unreadable::Corrupt(reason.chars().take(MAX_REASON_CHARS).collect())
}

/// 손상 원본을 CORRUPT_FILE 로 옮긴다. 성공 = 저장 가능. 실패면 원본을 지키려고 저장 불가.
fn backup(dir: &Path, err: &str) -> bool {
    match fs::rename(dir.join(FILE), dir.join(CORRUPT_FILE)) {
        Ok(()) => {
            log::warn!(target: "settings", "settings corrupt, using defaults, original moved path={CORRUPT_FILE} err={err:?}");
            true
        }
        Err(e) => {
            log::warn!(target: "settings", "settings corrupt and backup failed, using defaults, saving disabled path={FILE} err={err:?} backup_kind={:?} backup_err={e}", e.kind());
            false
        }
    }
}

/// 전체를 원자적으로 쓴다. `v1` 이 있으면 먼저 `.bak` 으로 남기고, 그게 실패하면 v2 를 쓰지 않는다.
/// 실패 = E_SAVE(메모리 값은 호출자가 바꾸지 않는다).
pub(super) fn write(dir: &Path, prefs: &Prefs, v1: Option<&[u8]>) -> Result<(), AppError> {
    let save = |what: &str, e: io::Error| {
        save_error().with_cause(format!("{what} kind={:?} err={e}", e.kind()))
    };
    if let Some(original) = v1 {
        storage::write_atomic(&dir.join(BAK_FILE), original).map_err(|e| save("backup v1", e))?;
        log::info!(target: "settings", "settings v1 original kept path={BAK_FILE}");
    }
    let file = FileOut {
        format_version: FORMAT_VERSION,
        ai: AiOut {
            order: &prefs.order,
            disabled: &prefs.disabled,
            models: &prefs.models,
            chatgpt: &prefs.chatgpt,
            usage: &prefs.usage,
        },
        general: &prefs.general,
    };
    let json = serde_json::to_vec(&file).expect("Prefs serializes to JSON (string keys only)");
    storage::write_atomic(&dir.join(FILE), &json).map_err(|e| save("write", e))
}

/// 오류 params 의 path 는 데이터 폴더 기준 상대 이름만(절대 경로는 로그에만).
pub(super) fn save_error() -> AppError {
    AppError::new(ErrorCode::Save, &[("path", FILE)])
}

/// 구독 연결 id(기본 우선순위 = 표 순서).
fn subs() -> Vec<&'static str> {
    (CONNS.iter().filter(|c| c.group == Group::Sub))
        .map(|c| c.id)
        .collect()
}

pub(super) fn is_sub(id: &str) -> bool {
    subs().contains(&id)
}

/// 구독 id 만, 중복은 첫 번째만.
fn sub_list(ids: impl IntoIterator<Item = String>, subs: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(subs.len());
    for id in ids {
        if subs.contains(&id.as_str()) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// order·disabled 는 구독 id 만·중복 제거, order 는 빠진 구독을 기본 순서대로 뒤에 붙임.
/// models 는 연결마다 하나(목록 밖·미지원·빠진 값은 기본, `ai::model::normalize`).
pub(super) fn normalize(prefs: Prefs) -> Prefs {
    let subs = subs();
    let models = (CONNS.iter())
        .map(|c| (c.id.to_owned(), pref(prefs.choice(c.id))))
        .collect();
    let all = subs.iter().map(|&s| s.to_owned());
    Prefs {
        order: sub_list(prefs.order.into_iter().chain(all), &subs),
        disabled: sub_list(prefs.disabled, &subs),
        models,
        ..prefs
    }
}

/// 파일 칸으로(카탈로그 안 값의 문자열).
pub(super) fn pref(choice: ModelChoice) -> ModelPref {
    ModelPref {
        model: choice.model.map(str::to_owned),
        effort: choice.effort.map(|e| e.as_str().to_owned()),
    }
}

fn defaults() -> Prefs {
    from_v2(&Value::Null)
}

/// 저장된 설정이 있었지만 못 읽었을 때의 기본값(`구독 사용량 조회` 만 끔).
fn lost_defaults() -> Prefs {
    Prefs {
        usage: usage_prefs::lost(),
        ..defaults()
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
