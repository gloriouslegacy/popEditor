// projects::history 테스트(history.rs 의 `mod tests`). design-format F7-5 표·F7-1 줄 상한·파일 4MiB 상한, 명세 F7 T7.2·T7.3 기반.
use std::path::PathBuf;

use popeditor_core::{ChatProvider, ChatResult, ProjectMeta};
use serde_json::{json, Value};

use super::*;

const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const AT: &str = "2026-12-09T22:10:03+09:00";
const MISSING: &str = "ffffffffffffffff";

fn design() -> Design {
    serde_json::from_str(DESIGN).unwrap()
}

fn entry(user: &str) -> ChatEntry {
    ChatEntry {
        at: AT.into(),
        user: user.into(),
        provider: ChatProvider {
            id: "claude".into(),
            name: "Claude".into(),
        },
        result: ChatResult::Ok {
            summary: "변경 없음".into(),
        },
    }
}

fn users(entries: &[ChatEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.user.as_str()).collect()
}

/// 새 저장소 + 프로젝트 1개 → (임시 폴더, 저장소, id, 프로젝트 폴더).
fn setup(name: &str) -> (TempDir, ProjectStore, String, PathBuf) {
    let tmp = TempDir::new(name);
    let store = ProjectStore::new(&tmp.0);
    let meta: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
    let id = store.create(meta, &design(), &[], &[]).unwrap().id;
    let dir = store.path(&id);
    (tmp, store, id, dir)
}

fn history(store: &ProjectStore, id: &str) -> History {
    store.history(id).unwrap().expect("project exists")
}

fn append(store: &ProjectStore, id: &str, user: &str) -> Option<Appended> {
    let _guard = store.lock();
    store.append_chat(id, entry(user)).unwrap()
}

fn preset(store: &ProjectStore, id: &str) -> Preset {
    store.existing_meta(id).unwrap().unwrap().preset
}

/// 유효한 JSON 을 뒤 공백으로 정확히 `len` 바이트로 늘린다.
fn padded(value: &Value, len: u64) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(value).unwrap();
    bytes.resize(len as usize, b' ');
    bytes
}

fn chat_json(entries: &[ChatEntry]) -> Value {
    json!({ "v": 1, "entries": entries })
}

#[test]
fn chat_append_round_trips_and_missing_is_empty() {
    let (_tmp, store, id, dir) = setup("chat_append");
    let h = history(&store, &id);
    assert!(h.chat.is_empty());
    assert!(!h.can_undo);

    let first = append(&store, &id, "제목 더 크게");
    assert_eq!(
        first,
        Some(Appended {
            entries: 1,
            dropped: 0
        })
    );
    append(&store, &id, "가격 빨간색");
    let chat = history(&store, &id).chat;
    assert_eq!(chat, [entry("제목 더 크게"), entry("가격 빨간색")]);
    let file: Value = serde_json::from_slice(&fs::read(dir.join(CHAT_FILE)).unwrap()).unwrap();
    assert_eq!(file, chat_json(&chat));

    // 원자적 쓰기: 임시 파일이 남지 않는다.
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["assets", CHAT_FILE, "design.json", "project.json"]);
}

#[test]
fn chat_over_line_limit_drops_oldest_whole_entries() {
    let (_tmp, store, id, dir) = setup("chat_limit");
    let full = limits::get().chat_lines_max / 2;
    let entries: Vec<ChatEntry> = (0..full).map(|i| entry(&i.to_string())).collect();
    fs::write(
        dir.join(CHAT_FILE),
        serde_json::to_vec(&chat_json(&entries)).unwrap(),
    )
    .unwrap();

    let appended = append(&store, &id, "new");
    assert_eq!(
        appended,
        Some(Appended {
            entries: full,
            dropped: 1
        })
    );
    let chat = history(&store, &id).chat;
    assert_eq!(chat.len() * 2, limits::get().chat_lines_max);
    assert_eq!(
        (chat[0].user.as_str(), chat[full - 1].user.as_str()),
        ("1", "new")
    );
}

#[test]
fn broken_chat_reads_empty_then_moves_to_bad_on_next_write() {
    let (_tmp, store, id, dir) = setup("chat_broken");
    let over = padded(&chat_json(&[entry("a")]), MAX_HISTORY_BYTES + 1);
    let cases: [(&str, Vec<u8>); 5] = [
        ("size over", over),
        ("json", b"{ not json".to_vec()),
        ("type", br#"{"v":1,"entries":"x"}"#.to_vec()),
        (
            "unknown result",
            br#"{"v":1,"entries":[{"result":"cancelled"}]}"#.to_vec(),
        ),
        ("missing v", br#"{"entries":[]}"#.to_vec()),
    ];
    // 두 번째 사례부터는 앞 사례의 `.bad` 가 있어 덮어쓰기도 확인한다.
    for (case, bytes) in cases {
        fs::write(dir.join(CHAT_FILE), &bytes).unwrap();
        let h = history(&store, &id);
        assert!(h.chat.is_empty(), "{case}");
        assert_eq!(
            fs::read(dir.join(CHAT_FILE)).unwrap(),
            bytes,
            "{case}: read never moves"
        );

        let appended = append(&store, &id, "after");
        assert_eq!(appended.map(|a| a.entries), Some(1), "{case}");
        assert_eq!(fs::read(dir.join(CHAT_BAD_FILE)).unwrap(), bytes, "{case}");
        assert_eq!(users(&history(&store, &id).chat), ["after"], "{case}");
    }
}

#[test]
fn chat_at_byte_limit_is_read_and_one_over_is_refused() {
    let (_tmp, store, id, dir) = setup("chat_bytes");
    let value = chat_json(&[entry("a")]);
    fs::write(dir.join(CHAT_FILE), padded(&value, MAX_HISTORY_BYTES)).unwrap();
    assert_eq!(users(&history(&store, &id).chat), ["a"]);
    fs::write(dir.join(CHAT_FILE), padded(&value, MAX_HISTORY_BYTES + 1)).unwrap();
    assert!(history(&store, &id).chat.is_empty());
}

#[test]
fn newer_chat_reads_empty_and_writes_are_skipped() {
    let (_tmp, store, id, dir) = setup("chat_newer");
    let newer = br#"{"v":2,"entries":[],"future":true}"#;
    fs::write(dir.join(CHAT_FILE), newer).unwrap();
    assert!(history(&store, &id).chat.is_empty());
    assert_eq!(append(&store, &id, "a"), None);
    assert_eq!(fs::read(dir.join(CHAT_FILE)).unwrap(), newer);
    assert!(!dir.join(CHAT_BAD_FILE).exists());
}

#[test]
fn undo_write_read_and_remove() {
    let (_tmp, store, id, dir) = setup("undo");
    let mut before = design();
    before.canvas.background = "#000000".into();
    store.write_undo(&id, AT, before.clone()).unwrap();
    assert!(history(&store, &id).can_undo);
    let undo = store
        .read_undo(&id, &preset(&store, &id))
        .expect("undo ready");
    assert_eq!((undo.v, undo.at.as_str()), (1, AT));
    let as_json = |d: &Design| serde_json::to_value(d).unwrap();
    assert_eq!(as_json(&undo.design), as_json(&before));

    // 1단계: 다시 쓰면 덮어쓴다.
    store.write_undo(&id, AT, design()).unwrap();
    let undo = store.read_undo(&id, &preset(&store, &id)).unwrap();
    assert_eq!(as_json(&undo.design), as_json(&design()));

    store.remove_undo(&id).unwrap();
    assert!(!dir.join(UNDO_FILE).exists());
    assert!(!history(&store, &id).can_undo);
    store.remove_undo(&id).unwrap(); // 없으면 성공(멱등)
}

#[test]
fn undo_is_ignored_when_broken_newer_invalid_or_canvas_differs() {
    let (_tmp, store, id, dir) = setup("undo_ignored");
    let preset = preset(&store, &id);
    let undo = |design: Value| json!({ "v": 1, "at": AT, "design": design });
    let good = serde_json::to_value(design()).unwrap();
    let mut canvas = good.clone();
    canvas["canvas"]["w"] = Value::from(preset.w + 1);
    let mut invalid = good.clone();
    invalid["elements"][0]["id"] = Value::from("NOT-HEX!");
    let mut newer = undo(good.clone());
    newer["v"] = Value::from(2);
    let cases: [(&str, Vec<u8>); 6] = [
        ("json", b"{ not json".to_vec()),
        ("missing v", br#"{"at":"x","design":{}}"#.to_vec()),
        ("newer", serde_json::to_vec(&newer).unwrap()),
        ("canvas", serde_json::to_vec(&undo(canvas)).unwrap()),
        ("invalid", serde_json::to_vec(&undo(invalid)).unwrap()),
        (
            "size over",
            padded(&undo(good.clone()), MAX_HISTORY_BYTES + 1),
        ),
    ];
    for (case, bytes) in cases {
        fs::write(dir.join(UNDO_FILE), &bytes).unwrap();
        assert!(!history(&store, &id).can_undo, "{case}");
        assert!(store.read_undo(&id, &preset).is_none(), "{case}");
        // 열기는 읽기만: 지우지 않고 다음 적용 때 덮어쓴다.
        assert_eq!(fs::read(dir.join(UNDO_FILE)).unwrap(), bytes, "{case}");
    }
    fs::write(dir.join(UNDO_FILE), padded(&undo(good), MAX_HISTORY_BYTES)).unwrap();
    assert!(history(&store, &id).can_undo, "at byte limit");
}

#[test]
fn history_of_missing_or_malformed_id_is_none() {
    let (_tmp, store, _id, _dir) = setup("history_none");
    assert!(store.history(MISSING).unwrap().is_none());
    assert!(store.history("../x").unwrap().is_none());
}

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-history-{pid}-{name}"));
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
