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
