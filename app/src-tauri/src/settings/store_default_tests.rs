// 기본 AI 저장 경계 테스트(mod.rs 의 `mod default_tests`, spec F22 T22.5): E_FORMAT·왕복·재시작 유지·읽기 관용.
use std::fs;

use serde_json::{json, Value};

use super::*;

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-settings-default-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    fn load(&self, raw: &Value) -> SettingsStore {
        fs::write(self.file(), raw.to_string()).unwrap();
        SettingsStore::load(&self.0)
    }

    fn file(&self) -> PathBuf {
        self.0.join("settings.json")
    }

    fn root(&self) -> Value {
        serde_json::from_slice(&fs::read(self.file()).unwrap()).unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

/// 저장 → 파일 `ai.default`(formatVersion 2 그대로) → 새 Store 로 다시 읽어 같다. 다른 칸은 그대로. None 이면 null.
#[test]
fn t22_5_default_round_trip() {
    let tmp = TempDir::new("round-trip");
    let store = tmp.load(&json!({"formatVersion": 2, "general": {"theme": "light"}}));
    let before = store.get();
    assert_eq!(before.default_ai, None);
    store.set_default(Some("codex")).unwrap();
    let root = tmp.root();
    assert_eq!(root["formatVersion"], 2);
    assert_eq!(root["ai"]["default"], "codex");
    let reloaded = SettingsStore::load(&tmp.0).get();
    assert_eq!(reloaded.default_ai.as_deref(), Some("codex"));
    assert_eq!(reloaded, store.get());
    let default_ai = None;
    assert_eq!(
        Prefs {
            default_ai,
            ..reloaded
        },
        before
    );

    store.set_default(None).unwrap();
    assert_eq!(tmp.root()["ai"]["default"], Value::Null);
    assert_eq!(SettingsStore::load(&tmp.0).get().default_ai, None);
}

/// 연결 7종 모두 받는다 — 키·로그인이 없어 지금 쓸 수 없는 연결도(F22 무결성).
#[test]
fn t22_5_every_conn_accepted() {
    let tmp = TempDir::new("all-conns");
    let store = SettingsStore::load(&tmp.0);
    for conn in &CONNS {
        store.set_default(Some(conn.id)).unwrap();
        let reloaded = SettingsStore::load(&tmp.0).get();
        assert_eq!(reloaded.default_ai.as_deref(), Some(conn.id));
    }
}

/// 7종 밖 id = E_FORMAT(field provider). 파일·메모리는 그대로.
#[test]
fn t22_5_unknown_id_is_format_error() {
    let tmp = TempDir::new("unknown");
    let store = tmp.load(&json!({"formatVersion": 2, "ai": {"default": "agy"}}));
    let bytes = fs::read(tmp.file()).unwrap();
    let before = store.get();
    let want = AppError::new(
        ErrorCode::Format,
        &[("field", "provider"), ("example", "claude")],
    );
    for bad in ["zz", "", "chatgpt", "Claude", " claude", "openrouter\n"] {
        assert_eq!(store.set_default(Some(bad)), Err(want.clone()), "{bad:?}");
    }
    assert_eq!(fs::read(tmp.file()).unwrap(), bytes);
    assert_eq!(store.get(), before);
}

/// 읽기: 칸 없음·null → 없음, 7종 밖·자료형이 다름 → 없음(WARN). 다른 칸은 그대로 읽고 파일은 다시 쓰지 않는다.
#[test]
fn t22_5_read_tolerates_bad_default() {
    let tmp = TempDir::new("read");
    let cases = [
        (json!({"formatVersion": 2}), None),
        (json!({"formatVersion": 2, "ai": {"default": null}}), None),
        (
            json!({"formatVersion": 2, "ai": {"default": "openrouter"}}),
            Some("openrouter"),
        ),
        (json!({"formatVersion": 2, "ai": {"default": "zz"}}), None),
        (json!({"formatVersion": 2, "ai": {"default": 3}}), None),
        (
            json!({"formatVersion": 2, "ai": {"default": ["claude"]}}),
            None,
        ),
        (json!({"formatVersion": 2, "ai": "claude"}), None),
        (
            json!({"formatVersion": 1, "ai": {"order": ["codex"]}}),
            None,
        ),
    ];
    for (raw, want) in cases {
        let bytes = raw.to_string().into_bytes();
        let prefs = tmp.load(&raw).get();
        assert_eq!(prefs.default_ai.as_deref(), want, "{raw}");
        assert_eq!(fs::read(tmp.file()).unwrap(), bytes, "{raw}");
    }
    let raw = json!({"formatVersion": 2, "ai": {"default": "zz"}, "general": {"theme": "dark"}});
    assert_eq!(tmp.load(&raw).get().general.theme, general::Theme::Dark);
}
