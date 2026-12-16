// projects::store 테스트(store.rs 의 `mod tests`). 명세 F10 T10.1(저장 경로)·T10.3·T10.4·T10.5, F3 T3.6.
use std::cell::Cell;

use serde_json::{json, Value};

use super::super::store_fs::{rel, RENAME_TRIES};
use super::*;

const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const NOW: &str = "2026-12-05T12:34:56+09:00";
const MISSING: &str = "ffffffffffffffff";

fn meta(name: &str) -> ProjectMeta {
    let mut m: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
    m.name = name.to_owned();
    m
}

fn design(background: &str) -> Design {
    let mut d: Design = serde_json::from_str(DESIGN).unwrap();
    d.canvas.background = background.to_owned();
    d
}

fn json_of(v: &impl Serialize) -> Value {
    serde_json::to_value(v).unwrap()
}

fn key(c: char) -> AssetKey {
    AssetKey::parse(&format!("{}.png", c.to_string().repeat(64))).expect("valid key")
}

/// 폴더 안 이름들(정렬).
fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

fn create(store: &ProjectStore, name: &str) -> ProjectMeta {
    store
        .create(meta(name), &design("#FFFFFF"), &[], &[])
        .unwrap()
}

fn save(store: &ProjectStore, id: &str, background: &str) -> Option<ProjectMeta> {
    store
        .save_design(id, &design(background), NOW, |_| Ok(()))
        .unwrap()
}

fn open(store: &ProjectStore, id: &str) -> Option<Opened> {
    store.open(id).unwrap()
}

/// 목록에서 열 수 있는(`ok`) 또는 broken 인 id 들(id 순).
fn ids(store: &ProjectStore, ok: bool) -> Vec<String> {
    let items = store.list().unwrap().into_iter();
    items
        .filter(|i| i.meta.is_some() == ok)
        .map(|i| i.id)
        .collect()
}

#[test]
fn t10_1_saved_design_is_restored_by_new_store() {
    let tmp = TempDir::new("t10_1");
    let store = ProjectStore::new(&tmp.0);
    let created = create(&store, "봄 세일");
    assert!(is_valid_id(&created.id) && created.id != "1111222233334444");
    let saved = save(&store, &created.id, "#112233").expect("project exists");
    assert_eq!(saved.updated_at, NOW);
    let folder = tmp.0.join(DIR).join(&created.id);
    assert_eq!(names(&folder), [ASSETS_DIR, DESIGN_FILE, META_FILE]);
    assert_eq!(names(&tmp.0.join(DIR)), [created.id.as_str()]);
    let opened = open(&ProjectStore::new(&tmp.0), &created.id).expect("reopened");
    assert_eq!(json_of(&opened.design), json_of(&design("#112233")));
    assert_eq!(json_of(&opened.meta), json_of(&saved));
    assert_eq!(opened.meta.name, "봄 세일");
    assert_eq!(opened.meta.created_at, "2026-12-05T11:00:00+09:00");
    assert!(open(&store, MISSING).is_none());
    assert!(save(&store, MISSING, "#000000").is_none());
    assert!(open(&store, "../tmp").is_none());
}

#[test]
fn create_copies_tmp_assets_and_failure_leaves_no_folder() {
    let tmp = TempDir::new("create");
    let from = tmp::tmp_assets_dir(&tmp.0);
    fs::create_dir_all(&from).unwrap();
    fs::write(from.join(key('a').as_str()), b"img").unwrap();
    // 로고는 presets/assets 에서만 — tmp 에 같은 키가 있어도 쓰지 않는다.
    let logos = tmp.0.join(PRESETS_DIR).join(ASSETS_DIR);
    fs::create_dir_all(&logos).unwrap();
    fs::write(logos.join(key('c').as_str()), b"logo").unwrap();
    fs::write(from.join(key('d').as_str()), b"tmp logo").unwrap();
    let store = ProjectStore::new(&tmp.0);
    let created = store
        .create(meta("자산"), &design("#FFFFFF"), &[key('a')], &[key('c')])
        .unwrap();
    let assets = tmp.0.join(DIR).join(&created.id).join(ASSETS_DIR);
    assert_eq!(fs::read(assets.join(key('a').as_str())).unwrap(), b"img");
    assert_eq!(fs::read(assets.join(key('c').as_str())).unwrap(), b"logo");
    // 없는 키(첨부 b·presets/assets 에 없는 로고 d) → E_SAVE(상대 경로), `.new-*` 도 새 폴더도 남지 않는다.
    for (attachments, logos, missing) in [
        (vec![key('a'), key('b')], vec![], key('b')),
        (vec![key('a')], vec![key('d')], key('d')),
    ] {
        let err = store
            .create(meta("실패"), &design("#FFFFFF"), &attachments, &logos)
            .unwrap_err();
        let rel = format!("assets/{}", missing.as_str());
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", &rel)]));
    }
    assert_eq!(names(&tmp.0.join(DIR)), [created.id.as_str()]);
}

#[test]
fn clean_staging_removes_only_new_folders() {
    let tmp = TempDir::new("staging");
    let store = ProjectStore::new(&tmp.0);
    store.clean_staging().expect("missing projects dir ok");
    let kept = create(&store, "남김");
    let dir = tmp.0.join(DIR);
    fs::create_dir_all(dir.join(".new-aaaaaaaaaaaaaaaa").join(ASSETS_DIR)).unwrap();
    fs::write(dir.join(".new-bbbbbbbbbbbbbbbb"), b"x").unwrap();
    assert_eq!(store.list().unwrap().len(), 1);
    store.clean_staging().expect("clean ok");
    assert_eq!(names(&dir), [kept.id]);
}

#[test]
fn t10_3_broken_projects_are_isolated() {
    let tmp = TempDir::new("t10_3");
    let store = ProjectStore::new(&tmp.0);
    let (a, b) = (create(&store, "정상 A"), create(&store, "정상 B"));
    let dir = tmp.0.join(DIR);
    let broken_meta = |id: &str, bytes: &[u8]| {
        fs::create_dir_all(dir.join(id)).unwrap();
        fs::write(dir.join(id).join(META_FILE), bytes).unwrap();
    };
    let with_id = |name: &str, id: &str| {
        let mut m = json_of(&meta(name));
        m["id"] = json!(id);
        m
    };
    broken_meta("0000000000000001", b"{not json");
    let mut newer = with_id("새 v", "0000000000000002");
    newer["v"] = json!(2);
    broken_meta("0000000000000002", &serde_json::to_vec(&newer).unwrap());
    let other_id = with_id("id 다름", "1111222233334444");
    broken_meta("0000000000000003", &serde_json::to_vec(&other_id).unwrap());
    let mut big = serde_json::to_vec(&with_id("큼", "0000000000000004")).unwrap();
    big.resize(MAX_META_BYTES as usize + 1, b' ');
    broken_meta("0000000000000004", &big);
    fs::create_dir_all(dir.join("0000000000000005")).unwrap(); // project.json 없음
    fs::create_dir_all(dir.join("not-a-project")).unwrap(); // 형식 밖 이름은 무시
    fs::write(dir.join(&b.id).join(DESIGN_FILE), b"{broken").unwrap();
    let mut expected = vec![a.id.clone(), b.id.clone()];
    expected.sort();
    assert_eq!(ids(&store, true), expected);
    let broken = ids(&store, false);
    let expected: Vec<String> = (1..=5).map(|n| format!("{n:016}")).collect();
    assert_eq!(broken, expected);
    assert!(open(&store, &a.id).is_some());
    for id in broken.iter().chain([&b.id]) {
        let file = if *id == b.id { DESIGN_FILE } else { META_FILE };
        let expected = AppError::new(ErrorCode::FileBroken, &[("file", &rel(id, file))]);
        assert_eq!(store.open(id).unwrap_err(), expected, "{id}");
    }
    assert!(store.delete("0000000000000001").unwrap());
    assert_eq!(store.list().unwrap().len(), 6);
}

#[test]
fn t10_4_same_name_projects_do_not_overwrite_each_other() {
    let tmp = TempDir::new("t10_4");
    let store = ProjectStore::new(&tmp.0);
    let (a, b) = (create(&store, "같은 이름"), create(&store, "같은 이름"));
    assert_ne!(a.id, b.id);
    save(&store, &a.id, "#AA0000").expect("a exists");
    let items = store.list().unwrap();
    assert_eq!(items.len(), 2);
    let same = |i: &ListItem| i.meta.as_ref().is_some_and(|m| m.name == "같은 이름");
    assert!(items.iter().all(same));
    let background = |id: &str| open(&store, id).expect("exists").design.canvas.background;
    assert_eq!(background(&a.id), "#AA0000");
    assert_eq!(background(&b.id), "#FFFFFF");
}

#[test]
fn t10_5_delete_removes_only_that_project_folder() {
    let tmp = TempDir::new("t10_5");
    let store = ProjectStore::new(&tmp.0);
    let (a, b) = (create(&store, "지울 것"), create(&store, "남길 것"));
    let exported = tmp.0.join("exports").join("지울 것_1.png");
    fs::create_dir_all(exported.parent().unwrap()).unwrap();
    fs::write(&exported, b"png").unwrap();
    assert!(store.delete(&a.id).unwrap());
    assert!(!store.delete(&a.id).unwrap());
    assert!(!store.delete("../exports").unwrap());
    assert_eq!(names(&tmp.0.join(DIR)), [b.id.as_str()]);
    assert_eq!(fs::read(&exported).unwrap(), b"png");
    assert!(open(&store, &a.id).is_none());
    assert!(open(&store, &b.id).is_some());
}

/// 처음 `denied` 번은 PermissionDenied, 그 뒤는 진짜 rename. `calls` 에 부른 횟수.
fn flaky_rename(denied: u32, calls: &Cell<u32>) -> impl FnMut(&Path, &Path) -> io::Result<()> + '_ {
    move |from, to| {
        calls.set(calls.get() + 1);
        if calls.get() <= denied {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        fs::rename(from, to)
    }
}

#[test]
fn delete_retries_permission_denied_then_succeeds() {
    let tmp = TempDir::new("delete_retry_ok");
    let store = ProjectStore::new(&tmp.0);
    let id = create(&store, "잠김").id;
    let calls = Cell::new(0);
    assert!(store
        .delete_with(&id, flaky_rename(RENAME_TRIES - 1, &calls))
        .unwrap());
    assert_eq!(calls.get(), RENAME_TRIES);
    assert!(open(&store, &id).is_none());
    assert!(names(&tmp.0.join(DIR)).is_empty());
}

#[test]
fn delete_denied_on_every_try_is_e_save_and_keeps_folder() {
    let tmp = TempDir::new("delete_retry_fail");
    let store = ProjectStore::new(&tmp.0);
    let id = create(&store, "계속 잠김").id;
    let calls = Cell::new(0);
    let err = store
        .delete_with(&id, flaky_rename(u32::MAX, &calls))
        .unwrap_err();
    let expected = AppError::new(ErrorCode::Save, &[("path", &format!("{DIR}/{id}"))]);
    assert_eq!(err, expected);
    let cause = err.cause().unwrap();
    assert!(cause.contains("kind=PermissionDenied"), "{cause}");
    assert!(cause.contains(&format!("tries={RENAME_TRIES}")), "{cause}");
    assert_eq!(calls.get(), RENAME_TRIES);
    assert!(open(&store, &id).is_some());
}

#[test]
fn delete_missing_folder_is_not_retried() {
    let tmp = TempDir::new("delete_retry_missing");
    let store = ProjectStore::new(&tmp.0);
    let calls = Cell::new(0);
    assert!(!store.delete_with(MISSING, flaky_rename(0, &calls)).unwrap());
    assert_eq!(calls.get(), 1);
}

#[test]
fn t3_6_preset_copy_survives_preset_edit_save_and_rename() {
    let tmp = TempDir::new("t3_6");
    let store = ProjectStore::new(&tmp.0);
    let created = create(&store, "복사본");
    let original = json_of(&created.preset);
    // 원래 프리셋 파일을 바꿔도(presets 모듈을 거치지 않고 파일로) 프로젝트 쪽은 읽지 않는다.
    let mut edited = original.clone();
    edited["name"] = json!("고친 프리셋");
    edited["w"] = json!(2000);
    let presets = tmp.0.join("presets");
    fs::create_dir_all(&presets).unwrap();
    let preset_file = presets.join(format!("{}.json", created.preset_source_id));
    fs::write(preset_file, serde_json::to_vec(&edited).unwrap()).unwrap();
    save(&store, &created.id, "#123456").expect("exists");
    let renamed = store.rename(&created.id, "새 이름", NOW).unwrap();
    let renamed = renamed.expect("exists");
    assert_eq!(renamed.name, "새 이름");
    assert_eq!(renamed.updated_at, NOW);
    let reopened = open(&ProjectStore::new(&tmp.0), &created.id).expect("exists");
    assert_eq!(json_of(&reopened.meta.preset), original);
    assert_eq!(reopened.meta.name, "새 이름");
    assert!(store.rename(MISSING, "x", NOW).unwrap().is_none());
}

#[test]
fn design_json_folder_or_link_is_broken_without_reading_target() {
    let tmp = TempDir::new("design_link");
    let store = ProjectStore::new(&tmp.0);
    let id = create(&store, "링크").id;
    let file = store.path(&id).join(DESIGN_FILE);
    let expected = AppError::new(ErrorCode::FileBroken, &[("file", &rel(&id, DESIGN_FILE))]);
    let cause = || {
        let err = store.open(&id).unwrap_err();
        assert_eq!(err, expected);
        err.cause().unwrap().to_owned()
    };
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert!(cause().contains("not a regular file"));
    fs::remove_dir(&file).unwrap();
    #[cfg(unix)]
    {
        // 대상은 열 수 있는 시안(표식 배경색) — 링크를 따라가면 열려 버린다.
        let target = tmp.0.join("outside.json");
        fs::write(&target, serde_json::to_vec(&design("#5EC12E")).unwrap()).unwrap();
        std::os::unix::fs::symlink(&target, &file).unwrap();
        let cause = cause();
        assert!(cause.contains("not a regular file"), "{cause}");
        assert!(!cause.contains("5EC12E"), "{cause}");
    }
}

#[test]
fn read_error_cause_has_no_raw_json_fragment() {
    let tmp = TempDir::new("raw_fragment");
    let store = ProjectStore::new(&tmp.0);
    let id = create(&store, "원문").id;
    let mut wrong_type = json_of(&design("#000000"));
    wrong_type["canvas"]["w"] = json!("SECRET-FRAGMENT");
    let cases = [
        (
            serde_json::to_vec(&wrong_type).unwrap(),
            "format invalid class=Data",
        ),
        (
            br#"{"v":1,"SECRET-FRAGMENT" 1}"#.to_vec(),
            "json class=Syntax line=1 column=",
        ),
    ];
    for (bytes, want) in cases {
        fs::write(store.path(&id).join(DESIGN_FILE), bytes).unwrap();
        let err = store.open(&id).unwrap_err();
        let cause = err.cause().unwrap();
        assert!(cause.contains(want), "{cause}");
        assert!(!cause.contains("SECRET"), "{cause}");
    }
}

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-projects-{pid}-{name}"));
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
