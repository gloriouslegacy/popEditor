// presets::store: `presets/<id>.json` 읽기·쓰기·목록·삭제와 이름 중복 검사, 저장·복제·삭제 흐름(명세 F3).
// 파일 쓰기는 storage::write_atomic 만 거친다. 저장·복제·삭제는 `lock()` 안에서 직렬화한다.
// core 검증 결과 → E_ 코드 매핑은 mod.rs(`to_app_error`)를 부른다.

use std::cmp::Ordering;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use popeditor_core::{
    copy_name, migrate, normalize_preset, validate_preset, validate_preset_name_unique, Invalid,
    Preset,
};

use super::{id6, load, to_app_error, warnings, PresetSummary, Saved};
use crate::error::{text_in, AppError, ErrorCode, Lang};
use crate::storage::{self, id};

pub(super) const DIR: &str = "presets";
const ID_HEX_LEN: usize = 16;
/// 이보다 큰 `<id>.json` 은 읽지 않고 손상 취급.
const MAX_FILE_BYTES: u64 = 1 << 20;

/// 프리셋 저장소(boot 가 데이터 폴더로 만들어 manage). 메모리 사본 없이 매번 파일을 읽는다.
pub(crate) struct PresetStore {
    pub(super) dir: PathBuf,
    lock: Mutex<()>,
}

impl PresetStore {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join(DIR),
            lock: Mutex::new(()),
        }
    }

    /// 저장·중복 검사·삭제를 한 줄로 세운다(읽기만 하는 목록·조회는 잡지 않음 — 쓰기는 rename 으로 원자적).
    pub(super) fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `id` 는 [`is_valid_id`] 를 통과한 값.
    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn exists(&self, id: &str) -> bool {
        self.path(id).is_file()
    }

    /// 없으면 None. 읽기·형식 실패 = E_FILE_BROKEN(자기 파일 손상 → fault, 사유는 원인으로).
    pub(super) fn read(&self, id: &str) -> Result<Option<Preset>, AppError> {
        read_file(&self.path(id), id).map_err(|err| {
            let e = AppError::new(ErrorCode::FileBroken, &[("file", &rel(id))]);
            e.with_cause(err).fault()
        })
    }

    /// 읽을 수 있는 프리셋 전부(순서 없음). 손상 파일은 빼고 WARN 한 줄. 폴더가 없으면 빈 목록.
    pub(super) fn all(&self) -> Result<Vec<Preset>, AppError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                let err = AppError::new(ErrorCode::FileBroken, &[("file", DIR)]);
                let cause = format!("dir kind={:?} {e}", e.kind());
                return Err(err.with_cause(cause).fault());
            }
        };
        let (mut out, mut skipped) = (Vec::new(), Vec::new());
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    skipped.push(format!("entry: {e}"));
                    continue;
                }
            };
            let name = entry.file_name();
            let id = name.to_str().and_then(|n| n.strip_suffix(".json"));
            let Some(id) = id.filter(|id| is_valid_id(id)) else {
                continue;
            };
            match read_file(&entry.path(), id) {
                Ok(Some(p)) => out.push(p),
                Ok(None) => {}
                Err(err) => skipped.push(format!("{id}.json: {err}")),
            }
        }
        if !skipped.is_empty() {
            log::warn!(target: "presets", "corrupt presets skipped dir={DIR} count={} files={skipped:?}", skipped.len());
        }
        Ok(out)
    }

    /// `<id>.json` 을 원자적으로 쓴다. 실패 = E_SAVE(원본은 그대로).
    fn write(&self, p: &Preset) -> Result<(), AppError> {
        let bytes = serde_json::to_vec_pretty(p).expect("Preset always serializes to JSON");
        fs::create_dir_all(&self.dir)
            .and_then(|()| storage::write_atomic(&self.path(&p.id), &bytes))
            .map_err(|e| {
                let err = AppError::new(ErrorCode::Save, &[("path", &rel(&p.id))]);
                err.with_cause(format!("write kind={:?} {e}", e.kind()))
            })
    }

    /// 지웠으면 true, 없었으면 false. 그 밖 실패 = E_SAVE.
    fn remove(&self, id: &str) -> Result<bool, AppError> {
        match fs::remove_file(self.path(id)) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => {
                let err = AppError::new(ErrorCode::Save, &[("path", &rel(id))]);
                Err(err.with_cause(format!("remove kind={:?} {e}", e.kind())))
            }
        }
    }
}

/// 화면에 보낼 수 있는 데이터 폴더 기준 상대 이름(절대 경로는 로그에도 오류에도 넣지 않음).
fn rel(id: &str) -> String {
    format!("{DIR}/{id}.json")
}

/// 없으면 Ok(None). JSON·형식 버전·타입 오류, 내용 id 가 파일 이름과 다르면 Err(사유).
fn read_file(path: &Path, id: &str) -> Result<Option<Preset>, String> {
    let size = fs::metadata(path).map_or(0, |m| m.len()); // 없음·실패는 아래 read 가 보고
    if size > MAX_FILE_BYTES {
        return Err(format!("size={size} over max={MAX_FILE_BYTES}"));
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("read kind={:?} {e}", e.kind())),
    };
    let json = serde_json::from_slice(&bytes).map_err(|e| format!("json {e}"))?;
    // shortcut: 변환 단계(STEPS)가 아직 없어 migrated_from 은 늘 None — 첫 단계 도입 때 .v<n>.bak 보관 추가.
    let p = migrate::read::<Preset>(json)
        .map_err(|e| format!("format {e}"))?
        .value;
    if p.id != id {
        return Err("id differs from file name".to_owned());
    }
    Ok(Some(p))
}

/// 저장 ID 형식: 소문자 16 hex.
pub(super) fn is_valid_id(id: &str) -> bool {
    id.len() == ID_HEX_LEN && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// 이름 중복(F3): 앞뒤 공백을 빼고 대소문자 무시, 같은 id(자기 자신)는 제외. 판정은 core.
pub(super) fn check_unique(all: &[Preset], p: &Preset) -> Result<(), Invalid> {
    let key = |s: &str| s.trim().to_lowercase();
    let others: Vec<String> = all
        .iter()
        .filter(|o| o.id != p.id)
        .map(|o| key(&o.name))
        .collect();
    let others: Vec<&str> = others.iter().map(String::as_str).collect();
    validate_preset_name_unique(&key(&p.name), &others)
}

/// 목록(이름순, 같은 이름은 id 순). 방향은 w·h 로 계산.
pub(super) fn list(store: &PresetStore) -> Result<Vec<PresetSummary>, AppError> {
    let mut items: Vec<PresetSummary> = store
        .all()?
        .into_iter()
        .map(|p| PresetSummary {
            orientation: match p.w.cmp(&p.h) {
                Ordering::Greater => "landscape",
                Ordering::Less => "portrait",
                Ordering::Equal => "square",
            },
            id: p.id,
            name: p.name,
            w: p.w,
            h: p.h,
        })
        .collect();
    // shortcut: 코드 포인트 순 비교(로캘 무관), 한글·영문 섞인 정렬이 어색하다는 요청이 오면 로캘 정렬로.
    items.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(items)
}

/// 저장. `id`(형식 검사 끝난 값)의 파일이 있으면 수정, 없거나 None 이면 새 id.
pub(super) fn save(store: &PresetStore, id: Option<String>, p: Preset) -> Result<Saved, AppError> {
    let _guard = store.lock();
    let id = id.filter(|id| store.exists(id));
    save_locked(store, id, p, &store.all()?)
}

/// 락 안: id 확정 → normalize → validate → 이름 중복 → 원자적 쓰기. `all` = 지금 저장된 프리셋.
fn save_locked(
    store: &PresetStore,
    id: Option<String>,
    mut p: Preset,
    all: &[Preset],
) -> Result<Saved, AppError> {
    p.id = match id {
        Some(id) => id,
        None => id::fresh(DIR, |k| store.exists(k), || id::new_id(DIR))?,
    };
    normalize_preset(&mut p);
    if let Some(invalid) = validate_preset(&p).first() {
        return Err(to_app_error(invalid, &p));
    }
    check_unique(all, &p).map_err(|invalid| to_app_error(&invalid, &p))?;
    store.write(&p)?;
    Ok(Saved {
        warnings: warnings(&p),
        preset: p,
    })
}

/// 복제(copy_name, 접미사 = language 카탈로그 문구 F14, 새 id, 저장과 같은 검사). 원본이 없으면 None.
pub(super) fn duplicate(
    store: &PresetStore,
    id: &str,
    language: &str,
) -> Result<Option<Saved>, AppError> {
    let lang = Lang::from_arg(language)?;
    let _guard = store.lock();
    let Some(mut p) = load(store, id)? else {
        return Ok(None);
    };
    let all = store.all()?;
    let names: Vec<&str> = all.iter().map(|o| o.name.as_str()).collect();
    let (one, nth) = (
        text_in(lang, "L_DEFAULT_COPY"),
        text_in(lang, "L_DEFAULT_COPY_N"),
    );
    p.name = copy_name(&p.name, &names, one, nth);
    save_locked(store, None, p, &all).map(Some)
}

/// 지웠으면 true. 형식 밖 id 는 404 성격이라 성공(false) + DEBUG.
pub(super) fn delete(store: &PresetStore, id: &str) -> Result<bool, AppError> {
    if !is_valid_id(id) {
        log::debug!(target: "presets", "delete ignored, id not in format id={:?}", id6(id));
        return Ok(false);
    }
    let _guard = store.lock();
    store.remove(id)
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeMap;

    use serde_json::{json, Value};

    use super::*;
    use crate::presets::{parse, validate, WarningDto};

    const TODAY: &str = "20261205";

    /// 화면이 새 프리셋으로 보내는 모양(v·id 없음).
    pub(in crate::presets) fn input(name: &str) -> Value {
        json!({
            "name": name, "w": 1080, "h": 1920, "grid": { "cols": 1, "rows": 1 },
            "outputs": ["png"], "dpi": 72, "colorSpace": "srgb",
            "fileNamePattern": "{project}_{preset}_{n}",
            "brand": { "logos": [], "colors": [],
                "titleFont": { "family": "Pretendard", "weight": 700 },
                "bodyFont": { "family": "Pretendard", "weight": 400 },
                "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
            "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 },
            "logoAnchor": "none"
        })
    }

    pub(in crate::presets) fn with(name: &str, ptr: &str, v: Value) -> Value {
        let mut i = input(name);
        *i.pointer_mut(ptr).expect("field exists") = v;
        i
    }

    /// 명령 경계와 같은 경로: parse → save.
    fn save_input(store: &PresetStore, input: Value) -> Result<Saved, AppError> {
        parse(input).and_then(|(id, p)| save(store, id, p))
    }

    fn json_of(p: &Preset) -> Value {
        serde_json::to_value(p).unwrap()
    }

    fn dup_name() -> AppError {
        AppError::new(ErrorCode::DupName, &[("field", "name")])
    }

    #[test]
    fn t3_1_saved_preset_is_restored_by_new_store() {
        let tmp = TempDir::new("t3_1");
        let saved = save_input(&PresetStore::new(&tmp.0), input(" 본관 1F 세로 ")).unwrap();
        let p = &saved.preset;
        assert!(is_valid_id(&p.id), "{}", p.id);
        assert_eq!((p.v, p.name.as_str()), (1, "본관 1F 세로"));
        let reopened = PresetStore::new(&tmp.0);
        let loaded = load(&reopened, &p.id).unwrap().expect("saved preset");
        assert_eq!(json_of(&loaded), json_of(p));
        let items = list(&reopened).unwrap();
        let summary = PresetSummary {
            id: p.id.clone(),
            name: "본관 1F 세로".to_owned(),
            w: 1080,
            h: 1920,
            orientation: "portrait",
        };
        assert_eq!(items, [summary]);
    }

    #[test]
    fn t3_2_boundaries_map_to_e_range_at_command_boundary() {
        let tmp = TempDir::new("t3_2");
        let store = PresetStore::new(&tmp.0);
        let cases = [
            ("/w", "w", [15, 16, 16384, 16385], "16", "16384"),
            ("/h", "h", [15, 16, 16384, 16385], "16", "16384"),
            ("/grid/cols", "grid.cols", [0, 1, 8, 9], "1", "8"),
            ("/grid/rows", "grid.rows", [0, 1, 8, 9], "1", "8"),
            ("/dpi", "dpi", [71, 72, 600, 601], "72", "600"),
        ];
        for (ptr, field, [lo_bad, lo, hi, hi_bad], min, max) in cases {
            let range = AppError::new(
                ErrorCode::Range,
                &[("field", field), ("min", min), ("max", max)],
            );
            let attempt = |v: u32| save_input(&store, with(&format!("{field} {v}"), ptr, json!(v)));
            assert_eq!(attempt(lo_bad).unwrap_err(), range, "{field}={lo_bad}");
            assert_eq!(attempt(hi_bad).unwrap_err(), range, "{field}={hi_bad}");
            attempt(lo).unwrap_or_else(|e| panic!("{field}={lo}: {e}"));
            attempt(hi).unwrap_or_else(|e| panic!("{field}={hi}: {e}"));
        }
        assert_eq!(list(&store).unwrap().len(), cases.len() * 2);
        let required = AppError::new(ErrorCode::Required, &[("field", "name")]);
        assert_eq!(save_input(&store, input("   ")).unwrap_err(), required);
    }

    #[test]
    fn t3_3_same_name_ignoring_case_and_spaces_is_e_dup_name() {
        let tmp = TempDir::new("t3_3");
        let store = PresetStore::new(&tmp.0);
        let first = save_input(&store, input("Hall 1F")).unwrap().preset;
        for variant in ["Hall 1F", " hall 1f ", "HALL 1F  "] {
            assert_eq!(
                save_input(&store, input(variant)).unwrap_err(),
                dup_name(),
                "{variant:?}"
            );
        }
        assert_eq!(list(&store).unwrap().len(), 1);
        let checked = validate(&store, input("hall 1F"), TODAY).unwrap();
        assert_eq!(checked.errors, [dup_name()]);
        let mut same = with("hall 1F ", "/dpi", json!(300));
        same["id"] = json!(first.id);
        let updated = save_input(&store, same).unwrap().preset;
        assert_eq!((updated.id.as_str(), updated.dpi), (first.id.as_str(), 300));
        assert_eq!(list(&store).unwrap().len(), 1);
    }

    #[test]
    fn t3_5_duplicate_twice_numbers_copy_names() {
        let tmp = TempDir::new("t3_5_dup");
        let store = PresetStore::new(&tmp.0);
        let src = save_input(&store, input("본관 1F 세로")).unwrap().preset;
        let dup = |id: &str, lang: &str| duplicate(&store, id, lang);
        let copy = || dup(&src.id, "ko").unwrap().expect("source exists").preset;
        let (a, b) = (copy(), copy());
        assert_eq!(a.name, "본관 1F 세로 복사본");
        assert_eq!(b.name, "본관 1F 세로 복사본 2");
        assert!(a.id != src.id && b.id != src.id && a.id != b.id);
        assert!(dup("ffffffffffffffff", "ko").unwrap().is_none());
        fs::write(tmp.0.join(DIR).join("dddddddddddddddd.json"), b"{broken").unwrap();
        let names: Vec<String> = list(&store).unwrap().into_iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "본관 1F 세로",
                "본관 1F 세로 복사본",
                "본관 1F 세로 복사본 2"
            ]
        );
        let hall = save_input(&store, input("Hall")).unwrap().preset;
        save_input(&store, input("hall 복사본")).unwrap();
        let hall_copy = |lang| dup(&hall.id, lang).unwrap().expect("source exists").preset;
        assert_eq!(hall_copy("ko").name, "Hall 복사본 2");
        assert_eq!(hall_copy("en").name, "Hall copy");
        assert_eq!(hall_copy("en").name, "Hall copy 2");
        let bad = AppError::new(
            ErrorCode::Format,
            &[("field", "language"), ("example", "ko")],
        );
        assert_eq!(dup(&hall.id, "fr").unwrap_err(), bad);
    }

    #[test]
    fn t3_5_save_and_validate_report_both_warnings() {
        let tmp = TempDir::new("t3_5_warn");
        let store = PresetStore::new(&tmp.0);
        let tile = WarningDto {
            code: "W_TILE_UNEVEN",
            params: BTreeMap::new(),
        };
        let uneven = save_input(&store, with("타일", "/grid/cols", json!(7))).unwrap();
        assert_eq!(uneven.warnings, [tile]);
        let mut big = with("큰 PDF", "/w", json!(16384));
        big["outputs"] = json!(["png", "pdf"]);
        let pdf = WarningDto {
            code: "W_PDF_PAGE_TOO_LARGE",
            params: BTreeMap::from([("dpi", "82".to_owned())]),
        };
        assert_eq!(
            validate(&store, big.clone(), TODAY).unwrap().warnings,
            [pdf]
        );
        assert_eq!(save_input(&store, big).unwrap().warnings.len(), 1);
        let checked = validate(&store, input("본관 1F 세로"), TODAY).unwrap();
        assert!(checked.errors.is_empty() && checked.warnings.is_empty());
        let example = checked.file_name_example.as_deref();
        assert_eq!(example, Some("{p}_본관 1F 세로_1.png"));
    }

    #[test]
    fn delete_is_idempotent_and_ignores_bad_ids() {
        let tmp = TempDir::new("delete");
        let store = PresetStore::new(&tmp.0);
        let id = save_input(&store, input("지울 것")).unwrap().preset.id;
        assert!(delete(&store, &id).unwrap());
        assert!(!delete(&store, &id).unwrap());
        assert!(!delete(&store, "../meta").unwrap());
        assert!(load(&store, &id).unwrap().is_none());
    }

    /// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
    pub(in crate::presets) struct TempDir(pub(in crate::presets) PathBuf);

    impl TempDir {
        pub(in crate::presets) fn new(name: &str) -> Self {
            let pid = std::process::id();
            let dir = std::env::temp_dir().join(format!("popeditor-presets-{pid}-{name}"));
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

    #[test]
    fn id_format_is_lowercase_16_hex_only() {
        assert!(is_valid_id("0123456789abcdef"));
        for bad in [
            "0123456789ABCDEF",
            "0123456789abcde",
            "../../etc/passwd",
            "",
        ] {
            assert!(!is_valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn t3_5_corrupt_or_mismatched_files_are_skipped_in_list() {
        let tmp = TempDir::new("corrupt");
        let dir = tmp.0.join(DIR);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("aaaaaaaaaaaaaaaa.json"), b"{not json").unwrap();
        fs::write(dir.join("bbbbbbbbbbbbbbbb.json"), br#"{"v":99}"#).unwrap();
        // 유효한 프리셋이지만 내용 id ≠ 파일 이름(e…), 1MiB 를 넘게 공백을 붙인 같은 id 파일(f…).
        let (_, mut p) = parse(input("크기·id")).unwrap();
        p.id = "ffffffffffffffff".to_owned();
        let valid = serde_json::to_vec(&p).unwrap();
        fs::write(dir.join("eeeeeeeeeeeeeeee.json"), &valid).unwrap();
        let mut big = valid;
        big.resize(MAX_FILE_BYTES as usize + 1, b' ');
        fs::write(dir.join("ffffffffffffffff.json"), big).unwrap();
        let store = PresetStore::new(&tmp.0);
        assert!(store.all().unwrap().is_empty());
        for id in ["aaaaaaaaaaaaaaaa", "eeeeeeeeeeeeeeee", "ffffffffffffffff"] {
            let file = format!("presets/{id}.json");
            let broken = AppError::new(ErrorCode::FileBroken, &[("file", &file)]);
            let err = load(&store, id).unwrap_err();
            assert_eq!(err, broken, "{id}");
            assert_eq!(err.level(), log::Level::Error, "{id}");
            assert!(err.cause().is_some(), "{id}");
        }
        assert!(store.read("cccccccccccccccc").unwrap().is_none());
    }
}
