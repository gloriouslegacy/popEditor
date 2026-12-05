// fonts::store: 업로드 폰트 검증·저장·삭제와 `fonts/index.json`(design-format F3, 명세 F11).
// 파일 쓰기는 storage(put_asset·write_atomic)만 거친다. index 갱신은 Mutex 로 직렬화한다.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use popeditor_render::Embedding;
use serde::{Deserialize, Serialize};
use tauri::http::StatusCode;

use super::builtin;
use super::cache::{FontBytes, FontCache};
use super::check;
use crate::error::{AppError, ErrorCode};
use crate::storage;

const INDEX_FILE: &str = "index.json";
/// 손상된 index 원본 보존 이름(다음 save 직전에 쓴다, 이미 있으면 덮어씀).
const CORRUPT_FILE: &str = "index.json.corrupt";
const INDEX_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum EmbeddingMode {
    Allowed,
    Outline,
}

impl From<Embedding> for EmbeddingMode {
    fn from(embedding: Embedding) -> Self {
        match embedding {
            Embedding::Allowed => Self::Allowed,
            Embedding::Outline => Self::Outline,
        }
    }
}

/// `fonts/index.json` 의 항목. 패밀리+굵기가 업로드 폰트의 식별자다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IndexEntry {
    pub(super) family: String,
    pub(super) weight: u16,
    italic: bool,
    pub(super) key: String,
    embedding: EmbeddingMode,
    original_name: String,
}

#[derive(Deserialize)]
struct IndexFile {
    v: u32,
    fonts: Vec<IndexEntry>,
}

/// 업로드 결과(화면 계약). status = `saved` | `conflict`(같은 패밀리·굵기가 있고 덮어쓰기 아님, 오류 아님).
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UploadOutcome {
    pub(super) status: &'static str,
    pub(super) family: String,
    pub(super) weight: u16,
}

/// 업로드 폰트 상태(boot 가 데이터 폴더로 만들어 manage). index 는 메모리 사본 + 디스크.
pub(crate) struct FontStore {
    data_dir: PathBuf,
    index: Mutex<Vec<IndexEntry>>,
    /// 손상된 index 원본(다음 save 가 CORRUPT_FILE 로 보존한 뒤 비운다).
    corrupt: Mutex<Option<Vec<u8>>>,
    cache: FontCache,
}

impl FontStore {
    /// `<data_dir>/fonts/index.json` 을 읽는다. 없으면 빈 목록, 손상이면 WARN 후 빈 목록(다른 기능은 정상).
    pub(crate) fn new(data_dir: &Path) -> Self {
        let (index, corrupt) = load_index(data_dir);
        Self {
            data_dir: data_dir.to_owned(),
            index: Mutex::new(index),
            corrupt: Mutex::new(corrupt),
            cache: FontCache::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<IndexEntry>> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn entries(&self) -> Vec<IndexEntry> {
        self.lock().clone()
    }

    /// `check::font` 검증 뒤 같은 패밀리·굵기면 conflict(덮어쓰기면 교체).
    /// 검증·해시·파일 쓰기는 index 락 밖, conflict 재확인·index 교체·save 는 락 안(`commit`).
    pub(super) fn upload(
        &self,
        name: &str,
        bytes: &[u8],
        overwrite: bool,
    ) -> Result<UploadOutcome, AppError> {
        let (ext, info) = check::font(name, bytes)?;
        let outcome = |status| UploadOutcome {
            status,
            family: info.family.clone(),
            weight: info.weight,
        };
        if !overwrite && position(&self.lock(), &info.family, info.weight).is_some() {
            return Ok(outcome("conflict"));
        }
        let key = storage::put_asset(&self.data_dir.join("fonts"), bytes, &ext)?;
        let entry = IndexEntry {
            family: info.family.clone(),
            weight: info.weight,
            italic: info.italic,
            key: key.as_str().to_owned(),
            embedding: info.embedding.into(),
            original_name: name.to_owned(),
        };
        self.commit(entry, overwrite, bytes, &ext).map(outcome)
    }

    /// 락 안: conflict 재확인 → index 교체·save. conflict·save 실패면 방금 쓴 키를 아무도 안 쓸 때 지운다.
    fn commit(
        &self,
        entry: IndexEntry,
        overwrite: bool,
        bytes: &[u8],
        ext: &str,
    ) -> Result<&'static str, AppError> {
        let key = entry.key.clone();
        let mut index = self.lock();
        let existing = position(&index, &entry.family, entry.weight);
        if existing.is_some() && !overwrite {
            self.release(&index, &key);
            return Ok("conflict");
        }
        // 락 밖 쓰기 뒤에 다른 삭제·conflict 가 이 키 파일을 지웠으면 다시 쓴다.
        let path = storage::resolve(&self.data_dir, "fonts", &key);
        if !path.is_some_and(|p| p.is_file()) {
            storage::put_asset(&self.data_dir.join("fonts"), bytes, ext)?;
        }
        let mut next = index.clone();
        let replaced = match existing {
            Some(i) => Some(std::mem::replace(&mut next[i], entry)),
            None => {
                next.push(entry);
                None
            }
        };
        if let Err(e) = self.save(&next) {
            self.release(&index, &key);
            return Err(e);
        }
        *index = next;
        if let Some(old) = replaced {
            self.release(&index, &old.key);
        }
        Ok("saved")
    }

    /// 내장 패밀리면 E_READONLY. 업로드분이면 index 에서 빼고 파일을 지운다. 없던 항목이면 Ok(false).
    pub(super) fn delete(&self, family: &str, weight: u16) -> Result<bool, AppError> {
        if check::is_builtin_family(family) {
            return Err(AppError::new(ErrorCode::ReadOnly, &[]));
        }
        let mut index = self.lock();
        let Some(i) = position(&index, family, weight) else {
            return Ok(false);
        };
        let mut next = index.clone();
        let removed = next.remove(i);
        self.save(&next)?;
        *index = next;
        self.release(&index, &removed.key);
        Ok(true)
    }

    /// 패밀리·굵기가 정확히 일치하는 폰트 바이트(render·export 용). 내장 → 업로드 순, 업로드분은 캐시.
    // shortcut: 캐시 LRU 상한 없음·로드와 무효화 사이 경합 미처리, 단계 4 에서 bytes 호출자가 생길 때 다시 본다.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "render·export(단계 4~6)가 호출할 crate 진입점")
    )]
    pub(crate) fn bytes(&self, family: &str, weight: u16) -> Option<FontBytes> {
        let builtin = builtin::fonts()
            .iter()
            .find(|f| f.family == family && f.weight == weight);
        if let Some(font) = builtin {
            return Some(FontBytes::Builtin(font.file.data));
        }
        let key = self
            .lock()
            .iter()
            .find(|e| e.family == family && e.weight == weight)?
            .key
            .clone();
        let data = self.cache.get_or_load(&key, || {
            let path = storage::resolve(&self.data_dir, "fonts", &key)?;
            storage::read_asset(&path)
                .map(Cow::into_owned)
                .inspect_err(|status| {
                    if *status == StatusCode::NOT_FOUND {
                        log::warn!(target: "fonts", "indexed font file missing path=fonts/{key}");
                    }
                })
                .ok()
        })?;
        Some(FontBytes::Upload(data))
    }

    /// index 전체를 원자적으로 쓴다. 실패 = E_SAVE(메모리 index 는 호출자가 바꾸지 않는다).
    /// 손상 원본이 남아 있으면 먼저 CORRUPT_FILE 로 보존한다(실패하면 index 도 쓰지 않음).
    fn save(&self, entries: &[IndexEntry]) -> Result<(), AppError> {
        let dir = self.data_dir.join("fonts");
        let json = serde_json::json!({ "v": INDEX_VERSION, "fonts": entries }).to_string();
        let write = |file: &str, bytes: &[u8]| {
            let path = dir.join(file);
            let result =
                fs::create_dir_all(&dir).and_then(|()| storage::write_atomic(&path, bytes));
            result.map_err(|e| {
                AppError::new(ErrorCode::Save, &[("path", &format!("fonts/{file}"))])
                    .with_cause(format_args!("index write kind={:?} err={e}", e.kind()))
            })
        };
        let mut corrupt = self.corrupt.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(raw) = corrupt.as_deref() {
            write(CORRUPT_FILE, raw)?;
            log::warn!(target: "fonts", "corrupt index preserved path=fonts/{CORRUPT_FILE} bytes={}", raw.len());
            *corrupt = None;
        }
        write(INDEX_FILE, json.as_bytes())
    }

    /// 캐시를 비우고, 남은 항목이 그 키를 안 쓰면 파일을 지운다. 지우기 실패는 WARN(index 에는 이미 없음).
    fn release(&self, index: &[IndexEntry], key: &str) {
        self.cache.invalidate(key);
        if index.iter().any(|e| e.key == key) {
            return;
        }
        let Some(path) = storage::resolve(&self.data_dir, "fonts", key) else {
            log::warn!(target: "fonts", "font file not removed, bad key in index key={key}");
            return;
        };
        match fs::remove_file(&path) {
            Ok(()) => log::debug!(target: "fonts", "font file removed path=fonts/{key}"),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => {
                log::warn!(target: "fonts", "font file remove failed path=fonts/{key} kind={:?} err={e}", e.kind());
            }
        }
    }
}

fn position(index: &[IndexEntry], family: &str, weight: u16) -> Option<usize> {
    index
        .iter()
        .position(|e| e.family == family && e.weight == weight)
}

/// (항목, 손상 원본). 없으면 빈 목록. 읽기·파싱 실패·모르는 v 는 WARN 후 빈 목록(파싱 실패·모르는 v 는 원본을 돌려줌).
/// 키 형식(fonts 영역 resolve)·패밀리 이름 규칙을 어긴 항목은 버리고 WARN.
fn load_index(data_dir: &Path) -> (Vec<IndexEntry>, Option<Vec<u8>>) {
    let bytes = match fs::read(data_dir.join("fonts").join(INDEX_FILE)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Vec::new(), None),
        Err(e) => {
            log::warn!(target: "fonts", "index read failed, using empty list path=fonts/{INDEX_FILE} err={e}");
            return (Vec::new(), None);
        }
    };
    let parsed = serde_json::from_slice::<IndexFile>(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|f| match f.v {
            INDEX_VERSION => Ok(f.fonts),
            v => Err(format!("unknown v={v}")),
        });
    let fonts = match parsed {
        Ok(fonts) => fonts,
        Err(err) => {
            log::warn!(target: "fonts", "index unreadable, using empty list, original kept as fonts/{CORRUPT_FILE} on next save path=fonts/{INDEX_FILE} err={err}");
            return (Vec::new(), Some(bytes));
        }
    };
    let total = fonts.len();
    let kept: Vec<IndexEntry> = fonts
        .into_iter()
        .filter(|e| {
            storage::resolve(data_dir, "fonts", &e.key).is_some() && check::valid_family(&e.family)
        })
        .collect();
    if kept.len() < total {
        log::warn!(target: "fonts", "index entries dropped (bad key or family) path=fonts/{INDEX_FILE} dropped={} kept={}", total - kept.len(), kept.len());
    }
    (kept, None)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::fonts::check::tests::{brand_fonts, builtin_data, renamed};

    /// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
    pub(in crate::fonts) struct TempDir(pub(in crate::fonts) PathBuf);

    impl TempDir {
        pub(in crate::fonts) fn new(name: &str) -> Self {
            let pid = std::process::id();
            let dir = std::env::temp_dir().join(format!("popeditor-fonts-{pid}-{name}"));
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

    fn type_error(file: &str) -> AppError {
        AppError::new(
            ErrorCode::FileType,
            &[("file", file), ("allowed", check::ALLOWED)],
        )
    }

    #[test]
    fn t11_3_woff_or_magic_mismatch_is_e_file_type() {
        let tmp = TempDir::new("type");
        let store = FontStore::new(&tmp.0);
        let (a, _) = brand_fonts();
        assert_eq!(store.upload("a.woff", &a, false), Err(type_error("a.woff")));
        assert_eq!(store.upload("a", &a, false), Err(type_error("a")));
        let woff = [b"wOFF".as_slice(), &a[4..]].concat();
        assert_eq!(
            store.upload("a.otf", &woff, false),
            Err(type_error("a.otf"))
        );
        assert_eq!(
            store.upload("a.ttf", b"OT", false),
            Err(type_error("a.ttf"))
        );
        assert!(store.entries().is_empty());
    }

    #[test]
    fn t11_3_builtin_family_name_is_e_readonly_ignoring_case() {
        let tmp = TempDir::new("readonly");
        let store = FontStore::new(&tmp.0);
        let readonly = Err(AppError::new(ErrorCode::ReadOnly, &[]));
        let same = builtin_data("Pretendard-Bold.otf");
        assert_eq!(store.upload("p.otf", same, false), readonly);
        let upper = renamed("Pretendard-Regular.otf", "Pretendard", "PRETENDARD");
        assert_eq!(store.upload("p.otf", &upper, true), readonly);
        assert!(!tmp.0.join("fonts").exists(), "nothing written");
    }

    #[test]
    fn t11_3_same_family_weight_conflicts_then_overwrite_replaces() {
        let tmp = TempDir::new("conflict");
        let store = FontStore::new(&tmp.0);
        let (a, b) = brand_fonts();
        let outcome = |status| UploadOutcome {
            status,
            family: "BrandSans1".into(),
            weight: 400,
        };
        assert_eq!(store.upload("A.OTF", &a, false), Ok(outcome("saved")));
        let key_a = store.entries()[0].key.clone();
        assert!(key_a.ends_with(".otf"));
        assert_eq!(store.upload("B.otf", &b, false), Ok(outcome("conflict")));
        assert_eq!(store.entries()[0].key, key_a, "conflict keeps the old font");
        assert_eq!(store.bytes("BrandSans1", 400).as_deref(), Some(&a[..]));

        assert_eq!(store.upload("B.otf", &b, true), Ok(outcome("saved")));
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].original_name, "B.otf");
        assert!(
            !tmp.0.join("fonts").join(&key_a).exists(),
            "old file removed"
        );
        assert!(tmp.0.join("fonts").join(&entries[0].key).is_file());
        assert_eq!(store.bytes("BrandSans1", 400).as_deref(), Some(&b[..]));

        // 같은 바이트로 다시 덮어써도 파일은 남는다(같은 키를 쓰는 항목이 있음).
        assert_eq!(store.upload("B.otf", &b, true), Ok(outcome("saved")));
        assert!(tmp.0.join("fonts").join(&entries[0].key).is_file());

        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(tmp.0.join("fonts/index.json")).unwrap()).unwrap();
        let expected = serde_json::json!({ "v": 1, "fonts": [{
            "family": "BrandSans1", "weight": 400, "italic": false,
            "key": entries[0].key, "embedding": "allowed", "originalName": "B.otf",
        }]});
        assert_eq!(saved, expected);
        assert_eq!(
            FontStore::new(&tmp.0).entries(),
            entries,
            "reload from disk"
        );
    }

    #[test]
    fn t11_3_delete_upload_removes_file_and_builtin_is_e_readonly() {
        let tmp = TempDir::new("delete");
        let store = FontStore::new(&tmp.0);
        let (a, _) = brand_fonts();
        store.upload("a.otf", &a, false).expect("upload");
        let key = store.entries()[0].key.clone();
        assert_eq!(store.delete("BrandSans1", 700), Ok(false));
        assert_eq!(store.delete("BrandSans1", 400), Ok(true));
        assert!(store.entries().is_empty());
        assert!(!tmp.0.join("fonts").join(&key).exists());
        assert!(store.bytes("BrandSans1", 400).is_none());
        assert!(FontStore::new(&tmp.0).entries().is_empty());
        let readonly = Err(AppError::new(ErrorCode::ReadOnly, &[]));
        assert_eq!(store.delete("Pretendard", 400), readonly);
        assert_eq!(store.delete("noto sans kr", 700), readonly);
    }

    #[test]
    fn t11_3_corrupt_index_is_empty_list_and_next_upload_rewrites_it() {
        let tmp = TempDir::new("corrupt");
        let fonts = tmp.0.join("fonts");
        fs::create_dir_all(&fonts).unwrap();
        let v2 = br#"{"v":2,"fonts":[]}"#;
        for bad in [&b"{not json"[..], v2] {
            fs::write(fonts.join(INDEX_FILE), bad).unwrap();
            assert!(FontStore::new(&tmp.0).entries().is_empty());
        }
        fs::write(fonts.join(CORRUPT_FILE), b"older").unwrap();
        let store = FontStore::new(&tmp.0);
        let (a, _) = brand_fonts();
        store
            .upload("a.otf", &a, false)
            .expect("upload after corrupt index");
        assert_eq!(FontStore::new(&tmp.0).entries().len(), 1);
        let kept = fs::read(fonts.join(CORRUPT_FILE)).unwrap();
        assert_eq!(kept, v2, "original preserved, older copy overwritten");
    }

    #[test]
    fn t11_3_index_save_failure_is_e_save_and_leaves_no_new_file() {
        let tmp = TempDir::new("savefail");
        let fonts = tmp.0.join("fonts");
        fs::create_dir_all(fonts.join(INDEX_FILE)).unwrap();
        let store = FontStore::new(&tmp.0);
        let (a, _) = brand_fonts();
        let err = store.upload("a.otf", &a, false).expect_err("index blocked");
        let path = format!("fonts/{INDEX_FILE}");
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", &path)]));
        assert_eq!(err.level(), log::Level::Error);
        assert!(err.cause().is_some_and(|c| c.starts_with("index write")));
        let abs = tmp.0.display().to_string();
        assert!(!format!("{err:?}").contains(&abs), "absolute path");
        assert!(store.entries().is_empty());
        let names: Vec<_> = fs::read_dir(&fonts)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [INDEX_FILE], "orphan font file removed");
    }

    #[test]
    fn t11_3_load_index_drops_entries_with_bad_key_or_family() {
        let tmp = TempDir::new("dropbad");
        let fonts = tmp.0.join("fonts");
        fs::create_dir_all(&fonts).unwrap();
        let key = format!("{}.otf", "a".repeat(64));
        let entry = |family: &str, key: &str| {
            serde_json::json!({ "family": family, "weight": 400, "italic": false,
                "key": key, "embedding": "allowed", "originalName": "a.otf" })
        };
        let fonts_json = [
            entry("Good", &key),
            entry("BadKey", "../a.otf"),
            entry("Png", &format!("{}.png", "a".repeat(64))),
            entry("Zero\u{200B}", &key),
        ];
        let index = serde_json::json!({ "v": 1, "fonts": fonts_json });
        fs::write(fonts.join(INDEX_FILE), index.to_string()).unwrap();
        let entries = FontStore::new(&tmp.0).entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].family, "Good");
    }
}
