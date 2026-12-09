// templates::store 테스트(store.rs 의 `mod tests`). 명세 F4 T4.1·T4.2(백엔드)·T4.3 과 이름 오류·손상 격리.
use serde_json::json;

use super::*;
use crate::templates::load;

const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");

fn design() -> Value {
    serde_json::from_str(DESIGN).unwrap()
}

fn save_named(store: &TemplateStore, name: &str) -> Result<Template, AppError> {
    save(store, name.to_owned(), design())
}

fn json_of(t: &Template) -> Value {
    serde_json::to_value(t).unwrap()
}

/// 내 템플릿 이름(목록 순서).
fn mine(store: &TemplateStore) -> Vec<String> {
    let items = list(store).unwrap().into_iter();
    items.filter(|t| !t.builtin).map(|t| t.name).collect()
}

#[test]
fn t4_1_first_run_lists_ten_builtins_by_orientation() {
    let tmp = TempDir::new("t4_1");
    let got: Vec<_> = list(&TemplateStore::new(&tmp.0))
        .unwrap()
        .into_iter()
        .map(|t| (t.name, t.orientation, t.builtin))
        .collect();
    let want: Vec<_> = [("세로", "portrait"), ("가로", "landscape")]
        .into_iter()
        .flat_map(|(ko, orientation)| {
            ["세일", "신상품", "이벤트", "층별안내", "브랜드소개"]
                .map(|kind| (format!("{kind} {ko}"), orientation, true))
        })
        .collect();
    assert_eq!(got, want);
    assert!(!tmp.0.join(DIR).exists(), "목록은 파일을 쓰지 않는다");
}

#[test]
fn t4_2_saved_template_is_listed_by_new_store_without_content_or_assets() {
    let tmp = TempDir::new("t4_2");
    let mut input = design();
    input["canvas"]["background"] = json!("#abcdef");
    let store = TemplateStore::new(&tmp.0);
    let saved = save(&store, " 봄세일 세로 v2 ".into(), input).unwrap();
    assert!(is_valid_id(&saved.id), "{}", saved.id);

    let mut want = design();
    want["canvas"]["background"] = json!("#ABCDEF");
    want["elements"][0]["src"] = Value::Null;
    want["elements"][2]["text"] = json!("제목");
    want["elements"][3]["text"] = json!("가격");
    let want = json!({ "v": 1, "id": saved.id, "name": "봄세일 세로 v2", "design": want });

    let reopened = TemplateStore::new(&tmp.0);
    let loaded = load(&reopened, &saved.id).unwrap().expect("saved template");
    assert_eq!(json_of(&loaded), want);
    let items = list(&reopened).unwrap();
    let last = items.last().unwrap();
    assert_eq!(items.len(), 11);
    assert_eq!((&last.id, last.orientation), (&saved.id, "portrait"));
    assert!(!last.builtin);
}

#[test]
fn t4_3_builtin_delete_is_e_readonly_and_own_delete_is_idempotent() {
    let tmp = TempDir::new("t4_3");
    let store = TemplateStore::new(&tmp.0);
    let id = save_named(&store, "지울 것").unwrap().id;
    let readonly = AppError::new(ErrorCode::ReadOnly, &[]);
    for builtin in builtin::all() {
        assert_eq!(delete(&store, &builtin.id).unwrap_err(), readonly);
        assert!(load(&store, &builtin.id).unwrap().is_some());
    }
    assert!(delete(&store, &id).unwrap());
    assert!(!delete(&store, &id).unwrap());
    assert!(!delete(&store, "../meta").unwrap());
    assert!(load(&store, &id).unwrap().is_none());
    assert!(load(&store, "../meta").unwrap().is_none());
    assert!(load(&store, "builtin-none").unwrap().is_none());
    assert_eq!(list(&store).unwrap().len(), 10);
}

#[test]
fn name_errors_follow_spec_and_write_nothing() {
    let tmp = TempDir::new("names");
    let store = TemplateStore::new(&tmp.0);
    let required = AppError::new(ErrorCode::Required, &[("field", "name")]);
    for blank in ["", "   "] {
        assert_eq!(save_named(&store, blank).unwrap_err(), required);
    }
    let params = [("field", "name"), ("min", "1"), ("max", "40")];
    let range = AppError::new(ErrorCode::Range, &params);
    assert_eq!(save_named(&store, &"가".repeat(41)).unwrap_err(), range);
    let dup = AppError::new(ErrorCode::DupName, &[("field", "name")]);
    assert_eq!(save_named(&store, " 세일 세로 ").unwrap_err(), dup);
    assert!(mine(&store).is_empty());

    let longest = "가".repeat(40);
    for ok in ["Hall 1F", "봄/여름", &longest] {
        save_named(&store, ok).unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    assert_eq!(save_named(&store, " hall 1f ").unwrap_err(), dup);
    assert_eq!(mine(&store), ["Hall 1F", &longest, "봄/여름"]);
}

#[test]
fn bad_design_is_rejected_before_write() {
    let tmp = TempDir::new("bad_design");
    let store = TemplateStore::new(&tmp.0);
    let format = design_error("");
    let cases = [
        ("", json!("text")),
        ("/v", json!(2)),
        ("/canvas/w", json!(0)),
        ("/elements/2/size", json!(0)),
        ("/elements", json!(vec![0; 501])),
    ];
    for (ptr, v) in cases {
        let mut input = design();
        *input.pointer_mut(ptr).expect("field exists") = v;
        let err = save(&store, "이름".into(), input).unwrap_err();
        assert_eq!(err, format, "{ptr}");
        assert!(err.cause().is_some_and(|c| !c.is_empty()), "{ptr}");
    }
    let mut big = design();
    big["elements"][2]["font"]["family"] = json!("x".repeat(MAX_FILE_BYTES as usize));
    let size = AppError::new(ErrorCode::FileSize, &[("file", "이름"), ("limit", "1")]);
    assert_eq!(save(&store, "이름".into(), big).unwrap_err(), size);
    assert!(mine(&store).is_empty());
}

#[test]
fn write_failure_is_e_save_with_relative_path() {
    let tmp = TempDir::new("e_save");
    let store = TemplateStore::new(&tmp.0);
    let mut t = builtin::all().remove(0);
    t.id = "aaaaaaaaaaaaaaaa".to_owned();
    fs::create_dir_all(store.path(&t.id).join("x")).unwrap();
    let path = [("path", "templates/aaaaaaaaaaaaaaaa.json")];
    let err = store.write(&t).unwrap_err();
    assert_eq!(err, AppError::new(ErrorCode::Save, &path));
    assert!(err.cause().is_some());
}

#[test]
fn corrupt_newer_or_mismatched_files_are_skipped_in_list() {
    let tmp = TempDir::new("corrupt");
    let store = TemplateStore::new(&tmp.0);
    let good = save_named(&store, "정상").unwrap();
    let file = |id: &str, bytes: &[u8]| fs::write(store.path(id), bytes).unwrap();
    file("aaaaaaaaaaaaaaaa", b"{not json");
    let mut newer = json_of(&good);
    newer["id"] = json!("bbbbbbbbbbbbbbbb");
    newer["v"] = json!(99);
    file("bbbbbbbbbbbbbbbb", newer.to_string().as_bytes());
    // 내용 id ≠ 파일 이름(e…), 1MiB 를 넘게 공백을 붙인 파일(f…).
    let mut valid = json_of(&good);
    valid["id"] = json!("ffffffffffffffff");
    let mut big = valid.to_string().into_bytes();
    file("eeeeeeeeeeeeeeee", &big);
    big.resize(MAX_FILE_BYTES as usize + 1, b' ');
    file("ffffffffffffffff", &big);
    assert_eq!(mine(&store), ["정상"]);
    for c in ["a", "b", "e", "f"] {
        let id = c.repeat(ID_HEX_LEN);
        let broken = AppError::new(ErrorCode::FileBroken, &[("file", &rel(&id))]);
        let err = load(&store, &id).unwrap_err();
        assert_eq!(err, broken, "{id}");
        assert_eq!(err.level(), log::Level::Error, "{id}");
    }
}

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-templates-{pid}-{name}"));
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
