// projects 수정 명령 테스트(edit.rs 의 `mod tests`): design-format F7-4 쓰기 순서·끊김 표, F7-2 되돌리기, 명세 F7 무결성
// (직접 호출 검증)·T7.2·T7.3·T7.11·T7.12(백엔드). 임시 데이터 폴더만 쓴다.
use std::fs;
use std::path::{Path, PathBuf};

use popeditor_core::Preset;
use serde::Serialize;
use serde_json::{json, Value};

use super::super::commands::reapply;
use super::*;

const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
/// minimal.json 의 생성·수정 시각.
const CREATED: &str = "2026-12-05T11:00:00+09:00";
const T1: &str = "2026-12-09T10:00:00+09:00";
const T2: &str = "2026-12-09T10:00:05+09:00";
const T3: &str = "2026-12-09T10:00:09+09:00";
const MISSING: &str = "ffffffffffffffff";

fn json_of(v: &impl Serialize) -> Value {
    serde_json::to_value(v).unwrap()
}

fn design() -> Design {
    serde_json::from_str(DESIGN).unwrap()
}

/// 제목(요소 2) x 만 바꾼 시안.
fn moved(x: i64) -> Design {
    let mut v: Value = serde_json::from_str(DESIGN).unwrap();
    v["elements"][2]["x"] = json!(x);
    serde_json::from_value(v).unwrap()
}

fn record(v: Value) -> EditRecord {
    serde_json::from_value(v).unwrap()
}

fn base(result: &str, provider: &str) -> Value {
    json!({ "result": result, "user": "  제목 더 크게 ", "provider": { "id": provider, "name": "Claude" } })
}

fn ok(before: &Design, after: &Design, provider: &str) -> EditRecord {
    let mut v = base("ok", provider);
    v["before"] = json_of(before);
    v["after"] = json_of(after);
    v["summary"] = json!("제목 72→96px");
    record(v)
}

fn failed(code: &str, provider: &str) -> EditRecord {
    let mut v = base("failed", provider);
    v["code"] = json!(code);
    v["message"] = json!("응답이 오지 않았습니다");
    record(v)
}

/// 새 저장소 + 프로젝트 1개(design = basic, lastProvider 없음) → (임시 폴더, 저장소, id, 프로젝트 폴더).
fn setup(name: &str) -> (TempDir, ProjectStore, String, PathBuf) {
    let tmp = TempDir::new(name);
    let store = ProjectStore::new(&tmp.0);
    let meta: ProjectMeta = serde_json::from_str(MINIMAL).unwrap();
    let id = store.create(meta, &design(), &[], &[]).unwrap().id;
    let dir = store.path(&id);
    (tmp, store, id, dir)
}

fn rec(store: &ProjectStore, id: &str, r: EditRecord, now: &str) -> Result<ProjectMeta, AppError> {
    record_edit(store, id, r, now).map(|s| s.expect("project exists").meta)
}

fn file(dir: &Path, name: &str) -> Value {
    serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap()
}

fn meta(store: &ProjectStore, id: &str) -> ProjectMeta {
    store.existing_meta(id).unwrap().unwrap()
}

/// (lastProvider, updatedAt) — project.json 에서.
fn stamp(store: &ProjectStore, id: &str) -> (Option<String>, String) {
    let m = meta(store, id);
    (m.last_provider, m.updated_at)
}

fn undo_design(store: &ProjectStore, id: &str) -> Option<Value> {
    let preset = meta(store, id).preset;
    store.read_undo(id, &preset).map(|u| json_of(&u.design))
}

fn chat(store: &ProjectStore, id: &str) -> Vec<ChatEntry> {
    store.history(id).unwrap().expect("project exists").chat
}

/// 그 자리에 비지 않은 폴더를 두어 원자적 쓰기(rename)를 실패시킨다.
fn block(dir: &Path, name: &str) {
    let _ = fs::remove_file(dir.join(name));
    fs::create_dir_all(dir.join(name).join("block")).unwrap();
}

fn save_err(id: &str, name: &str) -> AppError {
    AppError::new(
        ErrorCode::Save,
        &[("path", &format!("projects/{id}/{name}"))],
    )
}

fn range_user() -> AppError {
    let max = limits::get().edit_message_max_chars.to_string();
    AppError::new(
        ErrorCode::Range,
        &[("field", "user"), ("min", "1"), ("max", &max)],
    )
}

/// F7-4 ①~④: undo(before) → design(after) → chat(+항목, 정리됨) → project(lastProvider·updatedAt). 형식은 화면 모양(평평한 태그) 그대로.
#[test]
fn ok_writes_undo_design_chat_and_meta() {
    let (_tmp, store, id, dir) = setup("ok_writes");
    let m = rec(&store, &id, ok(&design(), &moved(120), "codex"), T1).unwrap();
    assert_eq!(
        (m.last_provider.as_deref(), m.updated_at.as_str()),
        (Some("codex"), T1)
    );
    assert_eq!(stamp(&store, &id), (Some("codex".into()), T1.into()));
    assert_eq!(file(&dir, "design.json"), json_of(&moved(120)));
    assert_eq!(undo_design(&store, &id), Some(json_of(&design())));
    assert_eq!(file(&dir, "undo.json")["at"], T1);
    let c = chat(&store, &id);
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].at.as_str(), c[0].user.as_str()), (T1, "제목 더 크게"));
    assert_eq!(
        c[0].result,
        ChatResult::Ok {
            summary: "제목 72→96px".into()
        }
    );
    assert!(store.history(&id).unwrap().unwrap().can_undo);
    // 없는 id·형식 밖 id = null, 아무것도 만들지 않음.
    assert!(
        record_edit(&store, MISSING, ok(&design(), &moved(1), "codex"), T1)
            .unwrap()
            .is_none()
    );
    // 프로젝트 삭제 = chat·undo 도 폴더째 사라진다.
    assert!(store.delete(&id).unwrap());
    assert!(!dir.exists());
}

/// ① undo 쓰기 실패 = E_SAVE, design·chat·project 그대로.
#[test]
fn undo_write_failure_is_e_save_and_nothing_follows() {
    let (_tmp, store, id, dir) = setup("undo_fail");
    block(&dir, "undo.json");
    let err = rec(&store, &id, ok(&design(), &moved(120), "codex"), T1).unwrap_err();
    assert_eq!(err, save_err(&id, "undo.json"));
    assert_eq!(file(&dir, "design.json"), json_of(&design()));
    assert!(!dir.join("chat.json").exists());
    assert_eq!(stamp(&store, &id), (None, CREATED.into()));
}

/// ② design 쓰기 실패 = E_SAVE. undo 만 쓰여 있음(= 화면 시안, 무해), chat·project 그대로.
#[test]
fn design_write_failure_is_e_save_after_undo_only() {
    let (_tmp, store, id, dir) = setup("design_fail");
    block(&dir, "design.json");
    let err = rec(&store, &id, ok(&design(), &moved(120), "codex"), T1).unwrap_err();
    assert_eq!(err, save_err(&id, "design.json"));
    assert_eq!(file(&dir, "undo.json")["design"], json_of(&design()));
    assert!(!dir.join("chat.json").exists());
    assert_eq!(stamp(&store, &id), (None, CREATED.into()));
}

/// ③ chat 쓰기 실패 = WARN 후 성공, ④ 는 그대로 한다.
#[test]
fn chat_write_failure_still_succeeds_and_saves_meta() {
    let (_tmp, store, id, dir) = setup("chat_fail");
    // 손상(폴더) chat.json 을 .bad 로 옮기지 못하게 비지 않은 .bad 폴더를 둔다.
    block(&dir, "chat.json");
    block(&dir, "chat.json.bad");
    let m = rec(&store, &id, ok(&design(), &moved(120), "codex"), T1).unwrap();
    assert!(
        dir.join("chat.json").join("block").is_dir(),
        "chat not written"
    );
    assert_eq!(m.last_provider.as_deref(), Some("codex"));
    assert_eq!(stamp(&store, &id), (Some("codex".into()), T1.into()));
    assert_eq!(file(&dir, "design.json"), json_of(&moved(120)));
    assert_eq!(undo_design(&store, &id), Some(json_of(&design())));
}

/// ③④ 둘 다 실패(쓰기 금지 폴더, 변경 0) = WARN 후 성공, 돌려준 메타는 저장된 값 그대로.
#[test]
fn chat_and_meta_write_failure_still_succeeds() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let (_tmp, store, id, dir) = setup("meta_fail");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        // root 는 권한을 무시하므로 쓰기 실패를 만들 수 없다.
        let probe = dir.join("probe");
        let writable = fs::write(&probe, b"x").is_ok();
        let result = (!writable).then(|| rec(&store, &id, ok(&design(), &design(), "codex"), T1));
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        let Some(result) = result else {
            eprintln!("permission checks ignored by this user, case not exercised");
            return;
        };
        let m = result.unwrap();
        assert_eq!((m.last_provider, m.updated_at), (None, CREATED.to_owned()));
        assert_eq!(stamp(&store, &id), (None, CREATED.into()));
        assert!(!dir.join("chat.json").exists());
    }
}

/// 변경 0(before == after) = chat + lastProvider 만, undo·design·updatedAt 그대로(M3).
#[test]
fn no_change_writes_chat_and_last_provider_only() {
    let (_tmp, store, id, dir) = setup("no_change");
    rec(&store, &id, ok(&design(), &moved(120), "claude"), T1).unwrap();
    let m = rec(&store, &id, ok(&moved(120), &moved(120), "codex"), T2).unwrap();
    assert_eq!(
        (m.last_provider.as_deref(), m.updated_at.as_str()),
        (Some("codex"), T1)
    );
    assert_eq!(stamp(&store, &id), (Some("codex".into()), T1.into()));
    assert_eq!(undo_design(&store, &id), Some(json_of(&design())));
    assert_eq!(file(&dir, "undo.json")["at"], T1);
    assert_eq!(file(&dir, "design.json"), json_of(&moved(120)));
    assert_eq!(chat(&store, &id).len(), 2);
}

/// T7.3·T7.11·T7.12: 실패·취소(E_CANCELLED)·적용 안 함 = chat 만, lastProvider·undo·design·updatedAt 그대로.
#[test]
fn failed_cancelled_and_not_applied_write_chat_only() {
    let (_tmp, store, id, dir) = setup("chat_only");
    rec(&store, &id, ok(&design(), &moved(120), "claude"), T1).unwrap();
    rec(&store, &id, failed("E_TIMEOUT", "codex"), T2).unwrap();
    rec(&store, &id, failed("E_CANCELLED", "codex"), T2).unwrap();
    let m = rec(&store, &id, record(base("notApplied", "codex")), T3).unwrap();
    assert_eq!(
        (m.last_provider.as_deref(), m.updated_at.as_str()),
        (Some("claude"), T1)
    );
    assert_eq!(stamp(&store, &id), (Some("claude".into()), T1.into()));
    assert_eq!(undo_design(&store, &id), Some(json_of(&design())));
    assert_eq!(file(&dir, "undo.json")["at"], T1);
    assert_eq!(file(&dir, "design.json"), json_of(&moved(120)));
    let results: Vec<Value> = chat(&store, &id)
        .iter()
        .map(|e| json_of(e)["result"].clone())
        .collect();
    assert_eq!(
        results,
        [
            json!("ok"),
            json!("failed"),
            json!("failed"),
            json!("notApplied")
        ]
    );
    let c = chat(&store, &id);
    let code = |e: &ChatEntry| match &e.result {
        ChatResult::Failed { code, .. } => code.clone(),
        _ => String::new(),
    };
    assert_eq!(
        (code(&c[1]), code(&c[2])),
        ("E_TIMEOUT".into(), "E_CANCELLED".into())
    );
}

/// 명세 F7 무결성: 명령 직접 호출도 문장·코드·제공자·before/after 를 검사하고, 어긋나면 아무것도 쓰지 않는다.
#[test]
fn direct_calls_are_validated_and_write_nothing() {
    let (_tmp, store, id, dir) = setup("validate");
    let max = limits::get().edit_message_max_chars;
    let with_user = |user: &str| {
        let mut v = base("notApplied", "claude");
        v["user"] = json!(user);
        record(v)
    };
    for user in ["", "   ", &"가".repeat(max + 1)] {
        let err = rec(&store, &id, with_user(user), T1).unwrap_err();
        assert_eq!(err, range_user(), "{}", user.chars().count());
    }
    for code in ["timeout", "E_", "E_time"] {
        let err = rec(&store, &id, failed(code, "claude"), T1).unwrap_err();
        assert_eq!(err, format_error("code", "E_TIMEOUT"), "{code}");
    }
    let long = "a".repeat(PROVIDER_MAX_CHARS + 1);
    let long_id = "a".repeat(PROVIDER_ID_MAX_CHARS + 1);
    for (pid, name) in [
        ("", "Claude"),
        (" ", "Claude"),
        ("Claude", "Claude"),
        ("claude_1", "Claude"),
        ("claude ", "Claude"),
        (long_id.as_str(), "Claude"),
        ("claude", ""),
        (long.as_str(), "Claude"),
        ("claude", long.as_str()),
    ] {
        let mut v = base("notApplied", pid);
        v["provider"]["name"] = json!(name);
        let err = rec(&store, &id, record(v), T1).unwrap_err();
        assert_eq!(err, format_error("provider", "claude"), "{pid:?} {name:?}");
    }
    let mut bad = json_of(&design());
    bad["canvas"]["w"] = json!(1081);
    let bad: Design = serde_json::from_value(bad).unwrap();
    for r in [ok(&bad, &design(), "claude"), ok(&design(), &bad, "claude")] {
        assert_eq!(
            rec(&store, &id, r, T1).unwrap_err(),
            format_error("L_FIELD_DESIGN", "Design")
        );
    }
    assert!(!dir.join("chat.json").exists());
    assert!(!dir.join("undo.json").exists());
    assert_eq!(file(&dir, "design.json"), json_of(&design()));
    assert_eq!(stamp(&store, &id), (None, CREATED.into()));
    // 경계값: 정확히 최대 글자 수·형식 안 최대 길이 제공자 id 는 통과.
    rec(&store, &id, with_user(&"가".repeat(max)), T1).unwrap();
    let id_max = "a-1".repeat(PROVIDER_ID_MAX_CHARS)[..PROVIDER_ID_MAX_CHARS].to_owned();
    let m = rec(&store, &id, ok(&design(), &design(), &id_max), T1).unwrap();
    assert_eq!(m.last_provider, Some(id_max));
    assert_eq!(chat(&store, &id).len(), 2);
}

/// design.json 상한을 넘기는 시안: basic + path d 최대 길이 요소 450개.
fn huge() -> Design {
    let mut v = json_of(&design());
    let d = format!(
        "M0 0{}",
        " L1 1".repeat((limits::get().path_d_max_chars - 4) / 5)
    );
    let els = v["elements"].as_array_mut().unwrap();
    for i in 0..450 {
        els.push(json!({ "id": format!("{i:08x}"), "kind": "shape", "geom": "path", "x": 0, "y": 0,
                         "w": 10, "h": 10, "rotation": 0.0, "d": d, "fill": "#FFCC00", "stroke": null }));
    }
    serde_json::from_value(v).unwrap()
}

/// 쓰기 전 상한: after(design.json)·before(undo.json)·자동 저장이 읽기 상한을 넘으면 E_FILE_SIZE, 아무것도 안 바뀜.
#[test]
fn oversized_design_or_undo_is_rejected_and_writes_nothing() {
    let (_tmp, store, id, dir) = setup("oversized");
    rec(&store, &id, ok(&design(), &moved(120), "claude"), T1).unwrap();
    let bytes = || ["design.json", "undo.json"].map(|f| fs::read(dir.join(f)).unwrap());
    let before = bytes();
    let size = |file: &str, max: usize| {
        let (file, limit) = (format!("projects/{id}/{file}"), (max >> 20).to_string());
        AppError::new(ErrorCode::FileSize, &[("file", &file), ("limit", &limit)])
    };
    let l = limits::get();
    let err = rec(&store, &id, ok(&moved(120), &huge(), "codex"), T2).unwrap_err();
    assert_eq!(err, size("design.json", l.design_file_max_bytes));
    let err = rec(&store, &id, ok(&huge(), &moved(120), "codex"), T2).unwrap_err();
    assert_eq!(err, size("undo.json", l.chat_file_max_bytes));
    let err = store.save_design(&id, &huge(), T2, |_| Ok(())).unwrap_err();
    assert_eq!(err, size("design.json", l.design_file_max_bytes));
    assert_eq!(bytes(), before);
    assert_eq!(chat(&store, &id).len(), 1);
    assert_eq!(stamp(&store, &id), (Some("claude".into()), T1.into()));
}

/// 상한 경계: 직렬화 길이가 정확히 max 면 쓰고, max+1 이면 E_FILE_SIZE·파일 그대로.
#[test]
fn write_json_allows_exactly_max_bytes() {
    let (_tmp, _store, id, dir) = setup("exact_max");
    let fits = json!({ "a": "x" });
    let max = serde_json::to_vec_pretty(&fits).unwrap().len() as u64;
    write_json(&dir, &id, "t.json", &fits, max).unwrap();
    let err = write_json(&dir, &id, "t.json", &json!({ "a": "xy" }), max).unwrap_err();
    let file_rel = format!("projects/{id}/t.json");
    assert_eq!(
        err,
        AppError::new(ErrorCode::FileSize, &[("file", &file_rel), ("limit", "0")])
    );
    assert_eq!(file(&dir, "t.json"), fits);
}

/// T7.2: 되돌리기 = before 정확 복원(그 뒤 직접 편집도 되돌림, 새 Store 로 다시 열어도), undo 지움·canUndo=false·updatedAt.
#[test]
fn undo_restores_before_exactly_and_removes_undo() {
    let (tmp, store, id, dir) = setup("undo_exact");
    rec(&store, &id, ok(&design(), &moved(120), "claude"), T1).unwrap();
    // 직접 편집(자동 저장).
    store.save_design(&id, &moved(300), T2, |_| Ok(())).unwrap();
    let reopened = ProjectStore::new(&tmp.0);
    assert!(reopened.history(&id).unwrap().unwrap().can_undo);
    let restored = undo(&reopened, &id, T3).unwrap().expect("project exists");
    assert_eq!(json_of(&restored), json_of(&design()));
    assert_eq!(file(&dir, "design.json"), json_of(&design()));
    assert!(!dir.join("undo.json").exists());
    assert!(!store.history(&id).unwrap().unwrap().can_undo);
    assert_eq!(stamp(&store, &id), (Some("claude".into()), T3.into()));
    // 1단계: 다시 되돌리면 오류, 아무것도 안 바뀜.
    let err = undo(&store, &id, T3).unwrap_err();
    assert_eq!(err, format_error("undo", "undo.json"));
    assert_eq!(file(&dir, "design.json"), json_of(&design()));
}

/// undo 는 1단계(마지막 AI 수정 직전만). 없는 id = null, 없음·무효(canvas 불일치) = E_FORMAT(undo), design 그대로.
#[test]
fn undo_is_one_step_and_missing_or_invalid_is_error() {
    let (_tmp, store, id, dir) = setup("undo_step");
    assert_eq!(
        undo(&store, &id, T1).unwrap_err(),
        format_error("undo", "undo.json")
    );
    assert!(undo(&store, MISSING, T1).unwrap().is_none());
    rec(&store, &id, ok(&design(), &moved(120), "claude"), T1).unwrap();
    rec(&store, &id, ok(&moved(120), &moved(200), "claude"), T2).unwrap();
    assert_eq!(
        json_of(&undo(&store, &id, T3).unwrap().unwrap()),
        json_of(&moved(120))
    );
    assert!(undo(&store, &id, T3).is_err());

    rec(&store, &id, ok(&moved(120), &moved(200), "claude"), T2).unwrap();
    let mut u = file(&dir, "undo.json");
    u["design"]["canvas"]["w"] = json!(1081);
    fs::write(dir.join("undo.json"), serde_json::to_vec(&u).unwrap()).unwrap();
    assert_eq!(
        undo(&store, &id, T3).unwrap_err(),
        format_error("undo", "undo.json")
    );
    assert_eq!(file(&dir, "design.json"), json_of(&moved(200)));
}

/// T7.12·F7-2 ②: 최신 프리셋 재적용 성공 뒤 undo 지움 → canUndo=false.
#[test]
fn reapply_removes_undo() {
    let (_tmp, store, id, dir) = setup("reapply");
    rec(&store, &id, ok(&design(), &moved(120), "claude"), T1).unwrap();
    let mut latest = json_of(&meta(&store, &id).preset);
    latest["h"] = json!(1080);
    let latest: Preset = serde_json::from_value(latest).unwrap();
    reapply(&store, &id, latest, T2)
        .unwrap()
        .expect("project exists");
    assert!(!dir.join("undo.json").exists());
    assert!(!store.history(&id).unwrap().unwrap().can_undo);
}

/// 읽을 때 validate_chat_entry 를 통과 못 한 항목은 버린다(메인 결정, WARN 한 줄). 나머지는 순서 그대로.
#[test]
fn history_drops_invalid_entries_on_read() {
    let (_tmp, store, id, dir) = setup("drop_invalid");
    let entry = |user: &str, code: &str| {
        json!({ "at": T1, "user": user, "provider": { "id": "claude", "name": "Claude" },
                "result": "failed", "code": code, "message": "m" })
    };
    let entries = [
        entry("a", "E_TIMEOUT"),
        entry(" ", "E_TIMEOUT"),
        entry("b", "bad"),
        entry("c", "E_CLI"),
    ];
    fs::write(
        dir.join("chat.json"),
        json!({ "v": 1, "entries": entries }).to_string(),
    )
    .unwrap();
    let users: Vec<String> = chat(&store, &id).into_iter().map(|e| e.user).collect();
    assert_eq!(users, ["a", "c"]);
}

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-project-edit-{pid}-{name}"));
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
