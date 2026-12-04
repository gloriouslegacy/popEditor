// settings::store: `settings.json` 읽기·원자적 쓰기·정규화(spec F2, f2-ai-structure §1).
// 형식 `{formatVersion:1, ai:{order:[..], auth:{id:"account"|"apiKey"}}}` — **되돌리기 어려움**, 바꾸면 버전을 올린다.
// 파일 쓰기는 storage::write_atomic 만. 알려진 제공자 id 는 ai::PROVIDERS 의 spec id.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Prefs;
use crate::ai;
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
    storage::write_atomic(&dir.join(FILE), &json).map_err(|e| {
        log::error!(target: "settings", "settings write failed path={FILE} kind={:?} err={e}", e.kind());
        save_error()
    })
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
pub(super) fn normalize(prefs: Prefs) -> Prefs {
    let known = known_ids();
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
    Prefs { order, auth }
}

fn defaults() -> Prefs {
    normalize(Prefs::default())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::{AuthMode, SettingsStore};
    use super::*;

    /// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let pid = std::process::id();
            let dir = std::env::temp_dir().join(format!("popeditor-settings-{pid}-{name}"));
            if dir.exists() {
                fs::remove_dir_all(&dir).expect("clear stale test dir");
            }
            fs::create_dir_all(&dir).expect("create test dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            if let Err(e) = fs::remove_dir_all(&self.0) {
                eprintln!("test dir cleanup failed {}: {e}", self.0.display());
            }
        }
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|&s| s.to_owned()).collect()
    }

    fn prefs(order: &[&str], api_key: &[&str]) -> Prefs {
        let auth = ["agy", "claude", "codex"].map(|id| {
            let mode = if api_key.contains(&id) {
                AuthMode::ApiKey
            } else {
                AuthMode::Account
            };
            (id.to_owned(), mode)
        });
        Prefs {
            order: ids(order),
            auth: auth.into(),
        }
    }

    /// T2.2: 우선순위·인증 방식 저장 → 새 Store 로 다시 읽으면 같다.
    #[test]
    fn saved_prefs_survive_reload() {
        let tmp = TempDir::new("reload");
        let store = SettingsStore::load(&tmp.0);
        assert_eq!(store.get(), prefs(&["claude", "codex", "agy"], &[]));
        assert!(!tmp.0.join(FILE).exists(), "defaults are not saved");
        store.set_order(ids(&["agy", "claude", "codex"])).unwrap();
        store.set_auth("claude", AuthMode::ApiKey).unwrap();
        let expected = prefs(&["agy", "claude", "codex"], &["claude"]);
        assert_eq!(store.get(), expected);
        assert_eq!(SettingsStore::load(&tmp.0).get(), expected);
        let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
        assert!(text.starts_with(r#"{"formatVersion":1,"ai":{"order":["agy","claude","codex"]"#));
    }

    #[test]
    fn normalizes_unknown_duplicate_and_missing_ids() {
        let mut input = prefs(&["x", "codex", "codex", "claude"], &["codex"]);
        input.auth.insert("x".into(), AuthMode::ApiKey);
        input.auth.remove("agy");
        let expected = prefs(&["codex", "claude", "agy"], &["codex"]);
        assert_eq!(normalize(input), expected);

        let tmp = TempDir::new("normalize-file");
        let raw = r#"{"formatVersion":1,"ai":{"order":["agy","zz","agy"],"auth":{"zz":"apiKey"}}}"#;
        fs::write(tmp.0.join(FILE), raw).unwrap();
        let got = SettingsStore::load(&tmp.0).get();
        assert_eq!(got, prefs(&["agy", "claude", "codex"], &[]));
    }

    #[test]
    fn corrupt_file_is_moved_aside_and_defaults_used() {
        let big = format!(r#"{{"formatVersion":1,"pad":"{}"}}"#, " ".repeat(64 * 1024));
        let cases = [
            ("json", "{not json".to_owned()),
            (
                "version0",
                r#"{"formatVersion":0,"ai":{"order":[],"auth":{}}}"#.to_owned(),
            ),
            ("noversion", r#"{"ai":{"order":[],"auth":{}}}"#.to_owned()),
            (
                "badauth",
                r#"{"formatVersion":1,"ai":{"order":[],"auth":{"claude":"x"}}}"#.to_owned(),
            ),
            ("big", big),
        ];
        for (name, raw) in cases {
            let tmp = TempDir::new(&format!("corrupt-{name}"));
            fs::write(tmp.0.join(FILE), &raw).unwrap();
            let store = SettingsStore::load(&tmp.0);
            assert_eq!(store.get(), defaults(), "{name}");
            assert!(!tmp.0.join(FILE).exists(), "{name}");
            assert_eq!(fs::read_to_string(tmp.0.join(CORRUPT_FILE)).unwrap(), raw);
            store
                .set_order(ids(&["codex"]))
                .expect("saving works after backup");
        }
    }

    /// 더 새 형식은 손상으로 옮기지 않고, 덮어쓰지 않도록 저장을 거부한다(E_SAVE).
    #[test]
    fn newer_format_is_read_only_defaults() {
        let tmp = TempDir::new("newer");
        let raw = r#"{"formatVersion":2,"ai":{"providers":[]}}"#;
        fs::write(tmp.0.join(FILE), raw).unwrap();
        let store = SettingsStore::load(&tmp.0);
        assert_eq!(store.get(), defaults());
        let err = store.set_order(ids(&["agy"])).expect_err("must refuse");
        assert_eq!(err, save_error());
        assert_eq!(store.get(), defaults());
        assert_eq!(fs::read_to_string(tmp.0.join(FILE)).unwrap(), raw);
        assert!(!tmp.0.join(CORRUPT_FILE).exists());
    }

    #[test]
    fn write_failure_is_e_save_and_keeps_memory() {
        let tmp = TempDir::new("write-fail");
        let dir = tmp.0.join("data");
        fs::create_dir(&dir).unwrap();
        let store = SettingsStore::load(&dir);
        store.set_order(ids(&["codex"])).unwrap();
        let before = store.get();
        fs::remove_dir_all(&dir).unwrap();
        let err = store
            .set_auth("claude", AuthMode::ApiKey)
            .expect_err("must fail");
        // params 는 데이터 폴더 기준 상대 이름만(절대 경로 없음).
        let expected = AppError::new(ErrorCode::Save, &[("path", "settings.json")]);
        assert_eq!(err, expected);
        assert!(!err.to_string().contains(&*dir.to_string_lossy()), "{err}");
        assert_eq!(err.to_string().split(':').next(), Some("E_SAVE"));
        assert_eq!(store.get(), before);
    }

    /// 값이 이전과 같으면 쓰지 않는다(폴더를 지워도 실패하지 않음).
    #[test]
    fn unchanged_value_skips_write() {
        let tmp = TempDir::new("unchanged");
        let dir = tmp.0.join("data");
        fs::create_dir(&dir).unwrap();
        let store = SettingsStore::load(&dir);
        store.set_auth("claude", AuthMode::ApiKey).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        store
            .set_auth("claude", AuthMode::ApiKey)
            .expect("no write");
        store
            .set_order(ids(&["claude", "codex"]))
            .expect("no write");
    }

    /// 칸 하나 빠진 v1 파일은 손상이 아니라 정규화로 채운다.
    #[test]
    fn missing_field_is_filled_not_corrupt() {
        let cases = [
            ("noauth", r#"{"formatVersion":1,"ai":{"order":["codex"]}}"#),
            (
                "noorder",
                r#"{"formatVersion":1,"ai":{"auth":{"agy":"apiKey"}}}"#,
            ),
        ];
        let expected = [
            prefs(&["codex", "claude", "agy"], &[]),
            prefs(&["claude", "codex", "agy"], &["agy"]),
        ];
        for ((name, raw), want) in cases.into_iter().zip(expected) {
            let tmp = TempDir::new(&format!("missing-{name}"));
            fs::write(tmp.0.join(FILE), raw).unwrap();
            assert_eq!(SettingsStore::load(&tmp.0).get(), want, "{name}");
            assert!(!tmp.0.join(CORRUPT_FILE).exists(), "{name}");
        }
    }

    /// 읽을 수 없는 자리(디렉터리) → 기본값, 원본을 지키려고 저장 거부(E_SAVE).
    #[test]
    fn unreadable_path_is_read_only_defaults() {
        let tmp = TempDir::new("unreadable");
        fs::create_dir(tmp.0.join(FILE)).unwrap();
        let store = SettingsStore::load(&tmp.0);
        assert_eq!(store.get(), defaults());
        let err = store.set_order(ids(&["agy"])).expect_err("must refuse");
        assert_eq!(err, save_error());
        assert!(tmp.0.join(FILE).is_dir());
    }

    #[test]
    fn corrupt_reason_is_capped_on_char_boundary() {
        let Unreadable::Corrupt(reason) = corrupt("가".repeat(300)) else {
            panic!("corrupt");
        };
        assert_eq!(reason.chars().count(), MAX_REASON_CHARS);
    }

    #[test]
    fn invalid_input_is_e_format_and_not_saved() {
        let tmp = TempDir::new("input");
        let store = SettingsStore::load(&tmp.0);
        let long = "a".repeat(33);
        let order_err = AppError::new(
            ErrorCode::Format,
            &[
                ("field", "order"),
                ("example", r#"["claude","codex","agy"]"#),
            ],
        );
        let id_err = AppError::new(ErrorCode::Format, &[("field", "id"), ("example", "claude")]);
        assert_eq!(store.set_order(vec!["claude".into(); 17]), Err(order_err));
        assert_eq!(store.set_order(vec![long.clone()]), Err(id_err.clone()));
        assert_eq!(store.set_auth(&long, AuthMode::ApiKey), Err(id_err.clone()));
        // 모르는 id 는 정규화로 버리지 않고 거부한다(파일을 쓰지 않음).
        assert_eq!(store.set_order(ids(&["agy", "x"])), Err(id_err.clone()));
        assert_eq!(store.set_auth("x", AuthMode::ApiKey), Err(id_err));
        assert!(!tmp.0.join(FILE).exists());
        assert_eq!(store.get(), defaults());
        store
            .set_order(vec!["codex".into(); 16])
            .expect("16 is allowed");
    }

    /// 파일에는 인증 방식 값 `apiKey` 말고 키 관련 칸·값이 없다.
    #[test]
    fn file_has_no_key_fields() {
        let tmp = TempDir::new("no-key");
        let store = SettingsStore::load(&tmp.0);
        store.set_auth("claude", AuthMode::ApiKey).unwrap();
        store.set_auth("codex", AuthMode::ApiKey).unwrap();
        let text = fs::read_to_string(tmp.0.join(FILE)).unwrap().to_lowercase();
        assert_eq!(text.matches("key").count(), 2, "{text}");
        assert_eq!(text.matches(r#":"apikey""#).count(), 2, "{text}");
        assert!(!text.contains("last4"), "{text}");
    }
}
