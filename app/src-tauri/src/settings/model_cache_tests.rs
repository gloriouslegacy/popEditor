// settings model_cache 테스트(model_cache.rs 의 `mod tests`). spec F12 모델 목록 줄(실패 땐 마지막 조회값 유지)·T12.25 확장.
// 등록부는 테스트 스레드마다 따로라, 재시작은 새 스레드로 흉내 낸다.
use std::path::PathBuf;
use std::thread;

use super::*;
use crate::ai::model;
use crate::settings::SettingsStore;

const MODEL: &str = "gpt-7-test";

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-models-cache-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    fn cache(&self) -> PathBuf {
        self.0.join(FILE)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

/// 새 스레드 = 빈 등록부(앱 재시작).
fn restart<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    thread::spawn(f).join().expect("restart thread")
}

fn openai_choice(dir: PathBuf) -> Option<&'static str> {
    restart(move || SettingsStore::load(&dir).get().choice("openai").model)
}

#[test]
fn t12_25_fetched_model_survives_restart_only_with_cache() {
    let d = TempDir::new("restart");
    let dir = d.0.clone();
    restart(move || {
        fetched::put("openai", owned(&[MODEL])).expect("put");
        save(&dir, "openai");
        let effort = model::normalize("openai", None, None)
            .effort
            .map(|e| e.as_str());
        let store = SettingsStore::load(&dir);
        store
            .set_model("openai", Some(MODEL), effort)
            .expect("saved");
    });
    assert_eq!(openai_choice(d.0.clone()), Some(MODEL));

    fs::remove_file(d.cache()).expect("remove cache");
    let settings = fs::read(d.0.join("settings.json")).expect("settings");
    let default = model::normalize("openai", None, None).model;
    assert_ne!(default, Some(MODEL));
    assert_eq!(openai_choice(d.0.clone()), default);
    let after = fs::read(d.0.join("settings.json")).expect("settings");
    assert_eq!(after, settings, "load does not rewrite settings.json");
}

#[test]
fn corrupt_file_removed_and_fixed_list_used() {
    let d = TempDir::new("corrupt");
    for bad in [&b"{not json"[..], br#"{"v":1,"lists":[]}"#] {
        fs::write(d.cache(), bad).expect("write");
        load(&d.0);
        assert!(!d.cache().exists(), "{}", String::from_utf8_lossy(bad));
        assert!(fetched::ids("openai").is_empty());
    }
}

#[test]
fn bad_top_level_or_version_removed() {
    let d = TempDir::new("bad-v");
    let bad = [
        json!([]),
        json!({"lists": {}}),
        json!({"v": "1", "lists": {}}),
        json!({"v": null, "lists": {}}),
    ];
    for body in bad {
        fs::write(d.cache(), body.to_string()).expect("write");
        load(&d.0);
        assert!(!d.cache().exists(), "{body}");
    }
}

#[test]
fn broken_file_removed_only_after_write_lock() {
    let d = TempDir::new("lock");
    fs::write(d.cache(), b"{not json").expect("write");
    let guard = WRITE.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = d.0.clone();
    let loader = thread::spawn(move || load(&dir));
    thread::sleep(std::time::Duration::from_millis(200));
    assert!(d.cache().exists(), "load must wait for the write lock");
    drop(guard);
    loader.join().expect("load thread");
    assert!(!d.cache().exists());
}

#[test]
fn directory_in_place_of_file_kept() {
    let d = TempDir::new("dir");
    fs::create_dir(d.cache()).expect("mkdir");
    load(&d.0);
    assert!(d.cache().is_dir());
    save(&d.0, "openai");
    assert!(d.cache().is_dir());
}

#[test]
fn symlink_not_followed_and_kept() {
    #[cfg(unix)]
    {
        let d = TempDir::new("symlink");
        let target = d.0.join("real.json");
        let body =
            json!({"v": 1, "lists": {"openai": {"at": "2026-12-15T00:00:00Z", "ids": [MODEL]}}});
        fs::write(&target, body.to_string()).expect("write");
        std::os::unix::fs::symlink(&target, d.cache()).expect("symlink");
        load(&d.0);
        assert!(fetched::ids("openai").is_empty());
        assert!(fs::symlink_metadata(d.cache()).expect("link").is_symlink());
        assert!(target.exists());
    }
}

#[test]
fn oversize_save_skipped_and_file_kept() {
    let d = TempDir::new("save-oversize");
    let max = limits::get().models_cache_max_bytes;
    let mut body = json!({"v": 1, "lists": {"pad": {"at": "2026-12-01T00:00:00Z", "ids": [""]}}});
    let pad = max - body.to_string().len() - 16;
    body["lists"]["pad"]["ids"][0] = json!("x".repeat(pad));
    let before = body.to_string().into_bytes();
    assert!(before.len() <= max);
    fs::write(d.cache(), &before).expect("write");
    fetched::put("openai", owned(&[MODEL])).expect("put");
    save(&d.0, "openai");
    assert_eq!(fs::read(d.cache()).expect("read"), before);
    assert_eq!(fetched::ids("openai"), [MODEL]);
}

#[test]
fn oversize_file_removed() {
    let d = TempDir::new("oversize");
    let max = limits::get().models_cache_max_bytes;
    fs::write(d.cache(), vec![b' '; max + 1]).expect("write");
    load(&d.0);
    assert!(!d.cache().exists());
}

#[test]
fn other_version_ignored_and_kept() {
    let d = TempDir::new("version");
    for v in [json!(2), json!(1.5), json!(-1)] {
        let body =
            json!({"v": v, "lists": {"openai": {"at": "2026-12-15T00:00:00Z", "ids": [MODEL]}}});
        fs::write(d.cache(), body.to_string()).expect("write");
        load(&d.0);
        assert!(fetched::ids("openai").is_empty());
        assert!(d.cache().exists(), "v={v}");
    }
}

#[test]
fn cli_unknown_and_bad_entries_skipped_per_conn() {
    let d = TempDir::new("skip");
    let at = "2026-12-15T00:00:00Z";
    let body = json!({"v": 1, "lists": {
        "claude": {"at": at, "ids": ["claude-opus-x"]},
        "nope": {"at": at, "ids": ["gpt-7-x"]},
        "google": "bad",
        "openai": {"at": at, "ids": [MODEL, "dall-e-3"]},
    }});
    fs::write(d.cache(), body.to_string()).expect("write");
    load(&d.0);
    assert_eq!(fetched::ids("openai"), [MODEL]);
    assert!(fetched::ids("claude").is_empty());
    assert!(fetched::ids("google").is_empty());
    assert!(d.cache().exists());
}

/// spec F2: 저장된 agy 목록도 `gemini-` 시작·`orchestrator` 없음만 남고, codex·HTTP 연결 목록은 그대로.
/// 등록부는 agy CLI id 그대로 두고 `ids` 는 바탕으로 보인다(F18).
#[test]
fn agy_cache_drops_non_gemini_and_orchestrator_only_for_agy() {
    let d = TempDir::new("agy-orch");
    let at = "2026-12-17T00:00:00Z";
    let mixed = [
        "gemini-4-neon-high",
        "gemini-pro-orchestrator",
        "gemini-pro-orchestrator-neon",
        "claude-opus-5-5-high",
    ];
    let codex = ["gpt-orchestrator-x", "o9-codex"];
    let openai = ["gpt-7-orchestrator", MODEL];
    let body = json!({"v": 1, "lists": {
        "agy": {"at": at, "ids": mixed},
        "codex": {"at": at, "ids": codex},
        "openai": {"at": at, "ids": openai},
    }});
    fs::write(d.cache(), body.to_string()).expect("write");
    load(&d.0);
    assert_eq!(fetched::stored("agy").0, ["gemini-4-neon-high"]);
    assert_eq!(fetched::ids("agy"), ["gemini-4-neon"]);
    assert_eq!(fetched::ids("codex"), codex);
    assert_eq!(fetched::ids("openai"), openai);
}

#[test]
fn save_keeps_other_conns() {
    let d = TempDir::new("save");
    let google = json!({"at": "2026-12-01T00:00:00Z", "ids": ["gemini-x"]});
    let body = json!({"v": 1, "lists": {"google": google}});
    fs::write(d.cache(), body.to_string()).expect("write");
    fetched::put("openai", owned(&[MODEL])).expect("put");
    save(&d.0, "openai");

    let saved: Value = serde_json::from_slice(&fs::read(d.cache()).unwrap()).unwrap();
    assert_eq!(saved["v"], 1);
    assert_eq!(saved["lists"]["google"], google);
    assert_eq!(saved["lists"]["openai"]["ids"], json!([MODEL]));
    let at = saved["lists"]["openai"]["at"].as_str().expect("at");
    chrono::DateTime::parse_from_rfc3339(at).expect("RFC3339 at");
}

#[test]
fn save_failure_only_warns_and_keeps_memory() {
    let d = TempDir::new("save-fail");
    fs::write(d.0.join("file"), b"x").expect("write");
    let dir = d.0.join("file").join("sub");
    fetched::put("openai", owned(&[MODEL])).expect("put");
    save(&dir, "openai");
    assert_eq!(fetched::ids("openai"), [MODEL]);
    assert!(!dir.join(FILE).exists());
}
