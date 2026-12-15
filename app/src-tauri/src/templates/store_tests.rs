// templates::store 테스트(store.rs 의 `mod tests`). 명세 F4 T4.1·T4.2(백엔드)·T4.3 과 이름 오류·손상 격리.
use serde_json::json;

use super::*;
use crate::templates::load;

const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");

fn design() -> Value {
    serde_json::from_str(DESIGN).unwrap()
}

fn save_named(store: &TemplateStore, name: &str) -> Result<Template, AppError> {
    save(store, name.to_owned(), design(), "ko")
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
    let want: Vec<_> = ["portrait", "landscape"]
        .into_iter()
        .flat_map(|orientation| {
            let upper = orientation.to_uppercase();
            ["SALE", "NEW", "EVENT", "FLOOR", "BRAND"]
                .map(|kind| (format!("L_TPL_BUILTIN_{kind}_{upper}"), orientation, true))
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
    let saved = save(&store, " 봄세일 세로 v2 ".into(), input, "ko").unwrap();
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
fn t14_10_placeholders_follow_language_argument() {
    let tmp = TempDir::new("t14_10");
    let store = TemplateStore::new(&tmp.0);
    let mut input = design();
    let title = input["elements"][2].clone();
    let roles = ["subtitle", "body", "required", ""];
    for (i, role) in roles.into_iter().enumerate() {
        let mut el = title.clone();
        el["id"] = json!(format!("0000000{i}"));
        match role {
            "" => drop(el.as_object_mut().unwrap().remove("role")),
            _ => el["role"] = json!(role),
        }
        input["elements"].as_array_mut().unwrap().push(el);
    }
    let ko = ["제목", "가격", "부제목", "본문", "필수 문구", "텍스트"];
    let en = [
        "Title",
        "Price",
        "Subtitle",
        "Body",
        "Required text",
        "Text",
    ];
    for (language, want) in [("ko", ko), ("en", en)] {
        let name = format!("자리표시 {language}");
        let t = save(&store, name, input.clone(), language).unwrap();
        let texts: Vec<&str> = (t.design.elements.iter())
            .filter_map(|el| match &el.kind {
                popeditor_core::ElementKind::Text(x) => Some(x.text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, want, "{language}");
    }
}

#[test]
fn t14_8_language_outside_ko_en_is_e_format_and_writes_nothing() {
    let tmp = TempDir::new("t14_8");
    let store = TemplateStore::new(&tmp.0);
    let params = [("field", "language"), ("example", "ko")];
    let format = AppError::new(ErrorCode::Format, &params);
    for bad in ["", "KO", "ja", "en-US", "system"] {
        let err = save(&store, "이름".into(), design(), bad).unwrap_err();
        assert_eq!(err, format, "{bad:?}");
    }
    assert!(mine(&store).is_empty());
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
fn builtin_names_are_dup_in_ko_and_en_but_their_keys_are_not() {
    let tmp = TempDir::new("builtin_names");
    let store = TemplateStore::new(&tmp.0);
    let dup = AppError::new(ErrorCode::DupName, &[("field", "name")]);
    for name in [
        " sale (portrait) ",
        "FLOOR GUIDE (LANDSCAPE)",
        "층별안내 가로",
    ] {
        assert_eq!(save_named(&store, name).unwrap_err(), dup, "{name}");
    }
    assert!(mine(&store).is_empty());
    save_named(&store, "l_tpl_builtin_sale_portrait").unwrap();
    assert_eq!(mine(&store), ["l_tpl_builtin_sale_portrait"]);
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
        let err = save(&store, "이름".into(), input, "ko").unwrap_err();
        assert_eq!(err, format, "{ptr}");
        assert!(err.cause().is_some_and(|c| !c.is_empty()), "{ptr}");
    }
    let mut big = design();
    big["elements"][2]["font"]["family"] = json!("x".repeat(MAX_FILE_BYTES as usize));
    let size = AppError::new(ErrorCode::FileSize, &[("file", "이름"), ("limit", "1")]);
    assert_eq!(save(&store, "이름".into(), big, "ko").unwrap_err(), size);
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
