// projects 목록·열기·삭제 명령 테스트(manage.rs 의 `mod tests`). 명세 F10 T10.3(손상 격리)·T10.4(같은 이름)·T10.5(삭제).
// 임시 데이터 폴더만 쓴다.
use std::fs;
use std::path::PathBuf;

use popeditor_core::{Design, ProjectMeta};
use serde_json::Value;

use super::*;

const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const MISSING: &str = "ffffffffffffffff";

fn design() -> Design {
    serde_json::from_str(DESIGN).unwrap()
}

/// 이름·수정 시각을 준 프로젝트를 만들고 새 id 를 돌려준다.
fn create(store: &ProjectStore, name: &str, updated_at: &str) -> String {
    let mut meta: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
    meta.name = name.to_owned();
    meta.updated_at = updated_at.to_owned();
    store.create(meta, &design(), &[], &[]).unwrap().id
}

/// project.json 이 JSON 이 아닌 프로젝트 폴더.
fn broken(dir: &TempDir, id: &str) {
    let folder = dir.0.join("projects").join(id);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("project.json"), b"{not json").unwrap();
}

/// 목록 순서대로 (이름, 손상이면 None).
fn names(items: &[ListItem]) -> Vec<Option<&str>> {
    fn name(i: &ListItem) -> Option<&str> {
        i.meta.as_ref().map(|m| m.name.as_str())
    }
    items.iter().map(name).collect()
}

fn folder_names(dir: &TempDir) -> Vec<String> {
    let entries = fs::read_dir(dir.0.join("projects")).unwrap();
    let mut out: Vec<String> = entries
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

#[test]
fn list_is_newest_first_by_actual_time_and_broken_last() {
    let tmp = TempDir::new("list_order");
    let store = ProjectStore::new(&tmp.0);
    assert!(list(&store).unwrap().is_empty(), "no projects dir");
    // 01:00Z · 02:00Z · 00:30Z — 문자열 비교면 첫 번째가 가장 최신이 된다.
    create(&store, "가운데", "2026-12-09T10:00:00+09:00");
    create(&store, "최신", "2026-12-09T02:00:00+00:00");
    create(&store, "오래됨", "2026-12-09T09:30:00+09:00");
    broken(&tmp, "0000000000000002");
    broken(&tmp, "0000000000000001");
    let items = list(&store).unwrap();
    let expected = [Some("최신"), Some("가운데"), Some("오래됨"), None, None];
    assert_eq!(names(&items), expected);
    let broken_ids: Vec<&str> = items[3..].iter().map(|i| i.id.as_str()).collect();
    assert_eq!(broken_ids, ["0000000000000001", "0000000000000002"]);
}

#[test]
fn t10_3_broken_project_is_listed_as_null_meta_and_others_open() {
    let tmp = TempDir::new("t10_3");
    let store = ProjectStore::new(&tmp.0);
    let ok = create(&store, "정상", "2026-12-09T10:00:00+09:00");
    broken(&tmp, "0000000000000001");
    let json = serde_json::to_value(list(&store).unwrap()).unwrap();
    assert_eq!(json[0]["id"], Value::from(ok.as_str()));
    assert_eq!(json[0]["meta"]["name"], "정상");
    assert_eq!(json[0]["meta"]["updatedAt"], "2026-12-09T10:00:00+09:00");
    assert_eq!(json[0]["meta"]["preset"]["name"], "본관 1F 세로");
    assert_eq!(json[1]["id"], "0000000000000001");
    assert!(json[1]["meta"].is_null());
    assert!(open(&store, &ok).unwrap().is_some());
    let file = [("file", "projects/0000000000000001/project.json")];
    let expected = AppError::new(crate::error::ErrorCode::FileBroken, &file);
    assert_eq!(open(&store, "0000000000000001").unwrap_err(), expected);
}

#[test]
fn t10_4_same_name_projects_are_both_listed_and_opened() {
    let tmp = TempDir::new("t10_4");
    let store = ProjectStore::new(&tmp.0);
    let a = create(&store, "같은 이름", "2026-12-09T10:00:00+09:00");
    let b = create(&store, "같은 이름", "2026-12-09T10:00:00+09:00");
    let items = list(&store).unwrap();
    assert_eq!(names(&items), [Some("같은 이름"); 2]);
    let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
    assert!(ids.contains(&a.as_str()) && ids.contains(&b.as_str()) && a != b);
}

#[test]
fn open_missing_or_bad_id_is_none() {
    let tmp = TempDir::new("open");
    let store = ProjectStore::new(&tmp.0);
    assert!(open(&store, MISSING).unwrap().is_none());
    assert!(open(&store, "../exports").unwrap().is_none());
}

/// 재적용이 design.json(새 크기)과 project.json(옛 프리셋) 사이에서 끊긴 상태 → 열 때 복사본 크기로 맞춰 다시 쓴다.
#[test]
fn open_refits_design_to_preset_copy_and_rewrites_design_json() {
    let tmp = TempDir::new("open_refit");
    let store = ProjectStore::new(&tmp.0);
    let mut meta: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
    let updated_at = meta.updated_at.clone();
    (meta.preset.w, meta.preset.h) = (1920, 1080);
    let id = store.create(meta, &design(), &[], &[]).unwrap().id;
    let opened = open(&store, &id).unwrap().expect("exists");
    let size = |o: &Opened| (o.design.canvas.w, o.design.canvas.h);
    assert_eq!(size(&opened), (1920, 1080));
    assert_eq!(opened.meta.updated_at, updated_at, "not a user edit");
    let stored = store.open(&id).unwrap().expect("exists");
    assert_eq!(size(&stored), (1920, 1080), "design.json rewritten");
    assert_eq!(stored.meta.updated_at, updated_at);
}

/// 복구는 락 안에서 다시 읽은 최신 design 기준: 락을 쥔 저장이 끝난 뒤의 design(배경)을 refit 해야 한다.
#[test]
fn open_refit_uses_design_reread_inside_lock() {
    use std::sync::mpsc;
    let tmp = TempDir::new("open_refit_lock");
    let store = ProjectStore::new(&tmp.0);
    let mut meta: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
    (meta.preset.w, meta.preset.h) = (1920, 1080);
    let id = store.create(meta, &design(), &[], &[]).unwrap().id;
    let mut newer = design();
    newer.canvas.background = "#123456".to_owned();
    let (entered, wait_entered) = mpsc::channel();
    let (release, wait_release) = mpsc::channel::<()>();
    let (store, id, newer) = (&store, &id, &newer);
    let opened = std::thread::scope(|s| {
        s.spawn(move || {
            let hold = |_: &mut ProjectMeta| {
                entered.send(()).unwrap();
                wait_release.recv().unwrap();
                Ok(())
            };
            store.save_design(id, newer, "2026-12-09T11:00:00+09:00", hold)
        });
        wait_entered.recv().unwrap();
        let opener = s.spawn(|| open(store, id));
        std::thread::sleep(std::time::Duration::from_millis(200)); // 첫 읽기(락 밖)가 옛 design 을 보도록
        release.send(()).unwrap();
        opener.join().unwrap()
    });
    let opened = opened.unwrap().expect("exists");
    assert_eq!(opened.design.canvas.background, "#123456");
    assert_eq!(
        (opened.design.canvas.w, opened.design.canvas.h),
        (1920, 1080)
    );
    let stored = store.open(id).unwrap().expect("exists");
    assert_eq!(
        stored.design.canvas.background, "#123456",
        "newest design kept"
    );
    assert_eq!(stored.meta.updated_at, "2026-12-09T11:00:00+09:00");
}

#[test]
fn list_dir_unreadable_is_fault_with_cause() {
    let tmp = TempDir::new("list_unreadable");
    fs::write(tmp.0.join("projects"), b"not a dir").unwrap();
    let err = list(&ProjectStore::new(&tmp.0)).unwrap_err();
    let expected = AppError::new(crate::error::ErrorCode::FileBroken, &[("file", "projects")]);
    assert_eq!(err, expected);
    assert!(err.cause().unwrap().contains("project dir unreadable"));
    assert_eq!(err.level(), log::Level::Error);
}

/// 열기·목록이 락 없이 도는 사이 삭제가 끼어도 손상(Err·broken)이 아니라 없음·건너뜀이어야 한다.
/// 쓰기 스레드가 패닉하면 읽기 루프도 멈추고 그 패닉으로 실패한다(끝없이 돌지 않음).
#[test]
fn open_and_list_during_delete_are_none_not_broken() {
    let tmp = TempDir::new("open_delete_race");
    let store = ProjectStore::new(&tmp.0);
    std::thread::scope(|s| {
        let writer = s.spawn(|| {
            for _ in 0..100 {
                let id = create(&store, "잠깐", "2026-12-09T10:00:00+09:00");
                assert!(store.delete(&id).unwrap());
            }
        });
        while !writer.is_finished() {
            for item in list(&store).unwrap() {
                assert!(item.meta.is_some(), "deleted folder listed as broken");
                open(&store, &item.id).expect("deleted while open = None, not broken");
            }
        }
        if let Err(panic) = writer.join() {
            std::panic::resume_unwind(panic);
        }
    });
}

#[test]
fn read_file_rejects_non_regular_project_json() {
    let tmp = TempDir::new("non_regular");
    let store = ProjectStore::new(&tmp.0);
    let id = create(&store, "폴더인 메타", "2026-12-09T10:00:00+09:00");
    let meta = tmp.0.join("projects").join(&id).join("project.json");
    fs::remove_file(&meta).unwrap();
    fs::create_dir(&meta).unwrap();
    let err = open(&store, &id).unwrap_err();
    assert!(
        err.cause().unwrap().contains("not a regular file"),
        "{err:?}"
    );
    assert!(list(&store).unwrap()[0].meta.is_none());
}

#[test]
fn linked_project_folder_is_not_listed_or_opened() {
    #[cfg(unix)]
    {
        let tmp = TempDir::new("linked");
        let store = ProjectStore::new(&tmp.0);
        let real = create(&store, "진짜", "2026-12-09T10:00:00+09:00");
        let dir = tmp.0.join("projects");
        std::os::unix::fs::symlink(dir.join(&real), dir.join("aaaaaaaaaaaaaaaa")).unwrap();
        let ids: Vec<String> = list(&store).unwrap().into_iter().map(|i| i.id).collect();
        assert_eq!(ids, [real]);
        assert!(open(&store, "aaaaaaaaaaaaaaaa").unwrap().is_none());
    }
}

#[test]
fn broken_list_log_is_cut_per_item_and_count() {
    let items: Vec<String> = (0..25)
        .map(|n| format!("{n:016}: {}", "x".repeat(300)))
        .collect();
    let line = super::super::store_fs::summarize(&items);
    assert!(line.ends_with("\"+5 more\"]"), "{line}");
    assert_eq!(line.matches("0000000000000019").count(), 1);
    assert!(!line.contains("0000000000000020"));
    assert!(!line.contains(&"x".repeat(200)), "item cut at 200 chars");
}

#[test]
fn t10_5_delete_removes_only_that_folder_and_missing_id_succeeds() {
    let tmp = TempDir::new("t10_5");
    let store = ProjectStore::new(&tmp.0);
    let gone = create(&store, "지울 것", "2026-12-09T10:00:00+09:00");
    let kept = create(&store, "남길 것", "2026-12-09T10:00:00+09:00");
    let exported = tmp.0.join("exports").join("지울 것_1.png");
    fs::create_dir_all(exported.parent().unwrap()).unwrap();
    fs::write(&exported, b"png").unwrap();
    assert!(store.delete(&gone).unwrap());
    assert_eq!(folder_names(&tmp), [kept.as_str()], "no .del- folder left");
    assert!(!store.delete(&gone).unwrap(), "missing id = Ok");
    assert!(!store.delete("../exports").unwrap(), "bad id = Ok");
    assert_eq!(fs::read(&exported).unwrap(), b"png");
    assert!(open(&store, &gone).unwrap().is_none());
    assert!(open(&store, &kept).unwrap().is_some());
}

#[test]
fn leftover_trash_is_hidden_from_list_and_cleaned_at_start() {
    let tmp = TempDir::new("trash");
    let store = ProjectStore::new(&tmp.0);
    let kept = create(&store, "남길 것", "2026-12-09T10:00:00+09:00");
    let trash = tmp.0.join("projects").join(".del-aaaaaaaaaaaaaaaa");
    fs::create_dir_all(trash.join("assets")).unwrap();
    assert_eq!(list(&store).unwrap().len(), 1);
    store.clean_staging().unwrap();
    assert_eq!(folder_names(&tmp), [kept]);
}

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-project-manage-{pid}-{name}"));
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
