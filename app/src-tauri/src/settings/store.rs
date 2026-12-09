// settings::store: `settings.json` 읽기·원자적 쓰기·정규화(spec F2, f2-ai-structure §1).
// 형식 `{formatVersion:1, ai:{order:[..], auth:{id:"account"|"apiKey"}, models:{id:{model,effort}}}}` — **되돌리기 어려움**,
// 바꾸면 버전을 올린다(models 는 칸 추가만이라 1 그대로, 2026-12-09 메인 결정).
// 파일 쓰기는 storage::write_atomic 만. 알려진 제공자 id 는 ai::PROVIDERS 의 spec id.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{ModelPref, Prefs};
use crate::ai;
use crate::ai::model::ModelChoice;
use crate::error::{AppError, ErrorCode};
use crate::storage;

pub(super) const FILE: &str = "settings.json";
/// 손상 원본을 옮겨 두는 이름(이미 있으면 덮어씀).
const CORRUPT_FILE: &str = "settings.json.corrupt";
const FORMAT_VERSION: u64 = 1;
/// 이보다 큰 파일은 해석하지 않고 손상 취급.
const MAX_FILE_BYTES: u64 = 64 * 1024;
/// 손상 사유 상한(문자). serde 오류에 섞인 파일 내용이 로그에 길게 남지 않도록.
const MAX_REASON_CHARS: usize = 200;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsFile<P> {
    format_version: u64,
    ai: P,
}

/// 형식 판별용(버전만 먼저 읽는다 — 더 새 형식은 모양이 달라도 손상으로 보지 않는다).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    format_version: u64,
}

enum Unreadable {
    Newer(u64),
    Corrupt(String),
}

/// (정규화한 값, 저장 가능 여부). 없음 → 기본값·저장 가능. 손상 → `.corrupt` 로 옮긴 뒤 기본값
/// (옮기기 실패면 저장 불가). 더 새 형식·읽기 실패 → 기본값·저장 불가(원본을 덮어쓰지 않음).
pub(super) fn read(dir: &Path) -> (Prefs, bool) {
    let path = dir.join(FILE);
    let bytes = match read_capped(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (defaults(), true),
        Err(e) => {
            log::warn!(target: "settings", "settings read failed, using defaults, saving disabled path={FILE} kind={:?} err={e}", e.kind());
            return (defaults(), false);
        }
    };
    match parse(&bytes) {
        Ok(prefs) => {
            log::debug!(target: "settings", "settings loaded path={FILE} bytes={}", bytes.len());
            (normalize(prefs), true)
        }
        Err(Unreadable::Newer(v)) => {
            log::warn!(target: "settings", "settings format newer than app, using defaults, saving disabled path={FILE} formatVersion={v}");
            (defaults(), false)
        }
        Err(Unreadable::Corrupt(err)) => (defaults(), backup(dir, &err)),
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

fn parse(bytes: &[u8]) -> Result<Prefs, Unreadable> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(corrupt(format!("larger than {MAX_FILE_BYTES} bytes")));
    }
    let serde_err = |e: serde_json::Error| corrupt(e.to_string());
    match serde_json::from_slice::<Version>(bytes)
        .map_err(serde_err)?
        .format_version
    {
        FORMAT_VERSION => {}
        v if v > FORMAT_VERSION => return Err(Unreadable::Newer(v)),
        v => return Err(corrupt(format!("formatVersion={v}"))),
    }
    let file: SettingsFile<Prefs> = serde_json::from_slice(bytes).map_err(serde_err)?;
    Ok(file.ai)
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

/// 전체를 원자적으로 쓴다. 실패 = E_SAVE(메모리 값은 호출자가 바꾸지 않는다).
pub(super) fn write(dir: &Path, prefs: &Prefs) -> Result<(), AppError> {
    let file = SettingsFile {
        format_version: FORMAT_VERSION,
        ai: prefs,
    };
    let json = serde_json::to_vec(&file).expect("Prefs serializes to JSON (string keys only)");
    storage::write_atomic(&dir.join(FILE), &json)
        .map_err(|e| save_error().with_cause(format!("write kind={:?} err={e}", e.kind())))
}

/// 오류 params 의 path 는 데이터 폴더 기준 상대 이름만(절대 경로는 로그에만).
pub(super) fn save_error() -> AppError {
    AppError::new(ErrorCode::Save, &[("path", FILE)])
}

/// 알려진 제공자 id(기본 순서).
fn known_ids() -> Vec<&'static str> {
    ai::PROVIDERS.iter().map(|p| p.spec().id).collect()
}

pub(super) fn is_known(id: &str) -> bool {
    known_ids().contains(&id)
}

/// 모르는 id 버림·중복 제거·빠진 id 는 기본 순서대로 뒤에 붙임. auth 는 알려진 id 마다 하나(빠지면 account).
/// models 도 알려진 id 마다 하나(목록 밖·미지원·빠진 값은 기본, `ai::model::normalize`).
pub(super) fn normalize(prefs: Prefs) -> Prefs {
    let known = known_ids();
    let models = known
        .iter()
        .map(|&id| (id.to_owned(), pref(prefs.choice(id))))
        .collect();
    let mut order: Vec<String> = Vec::with_capacity(known.len());
    for id in prefs
        .order
        .into_iter()
        .chain(known.iter().map(|&k| k.to_owned()))
    {
        if known.contains(&id.as_str()) && !order.contains(&id) {
            order.push(id);
        }
    }
    let auth = known
        .iter()
        .map(|&id| {
            (
                id.to_owned(),
                prefs.auth.get(id).copied().unwrap_or_default(),
            )
        })
        .collect();
    Prefs {
        order,
        auth,
        models,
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
    normalize(Prefs::default())
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
