// settings 키 노출 테스트(commands_tests.rs 의 하위 모듈): T12.8 — 키 연결 4종의 키를 저장한 뒤 데이터 폴더 파일
// 바이트·settings_get DTO JSON·저장 응답·오류에 원문이 없고, 끝 4자리는 API 키 연결의 keyLast4 값으로만 보인다.
// 실제 ai::keys 경로(테스트 빌드는 메모리 자격 증명 대역)를 쓰고, OpenRouter 는 PKCE 로그인이 쓰는 `save_login` 으로 저장한다.
use super::*;

const OPENROUTER: &str = "openrouter";
/// 표식 조각. 실제 키 접두어를 흉내 내지 않는다(패턴 가림이 대신 숨기면 검사가 약해진다).
const MARK: &str = "LEAKMARK";
/// (연결, 표식 키, 끝 4자리).
const KEYS: [(&str, &str, &str); 4] = [
    ("anthropic", "popeditor-LEAKMARK-anthropic-Qx1a", "Qx1a"),
    ("openai", "popeditor-LEAKMARK-openai-Qx2b", "Qx2b"),
    ("google", "popeditor-LEAKMARK-google-Qx3c", "Qx3c"),
    (OPENROUTER, "popeditor-LEAKMARK-openrouter-Qx4d", "Qx4d"),
];

fn count(hay: &[u8], needle: &str) -> usize {
    let needle = needle.as_bytes();
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

fn wire(v: &impl serde::Serialize) -> Vec<u8> {
    serde_json::to_vec(v).expect("serializes")
}

/// 표식 0건. 끝 4자리는 `in_dto` 면 `"keyLast4":"…"` 자리에만(OpenRouter 는 늘 0건), 아니면 어디에도 없다.
fn assert_clean(what: &str, bytes: &[u8], in_dto: bool) {
    let text = String::from_utf8_lossy(bytes);
    assert_eq!(count(bytes, MARK), 0, "{what}: {text}");
    for (id, _, last4) in KEYS {
        let field = format!(r#""keyLast4":"{last4}""#);
        let allowed = match in_dto && id != OPENROUTER {
            true => count(bytes, &field),
            false => 0,
        };
        assert_eq!(count(bytes, last4), allowed, "{what} {id}: {text}");
    }
}

/// 화면으로 가는 JSON·Debug(params·원인)·로그 조각 모두.
fn assert_clean_err(what: &str, err: &AppError) {
    let json = String::from_utf8_lossy(&wire(err)).into_owned();
    let text = format!("{err:?} {} {json}", err.for_log());
    assert_clean(what, text.as_bytes(), false);
}

#[test]
fn t12_8_four_key_conns_leave_no_raw_key_in_file_dto_response_or_error() {
    let _store = keys::tests::store_lock();
    let f = Fixture::new("key-leak");
    let status = FakeStatus::default();
    let ctx = Ctx {
        cache: &status,
        keys: &OsKeys,
        ..f.ctx()
    };
    for (id, key, _) in KEYS {
        let saved = match id {
            OPENROUTER => keys::save_login(id, key).and_then(|()| current(&ctx)),
            _ => save_key(&ctx, id, key),
        };
        assert_clean(id, &wire(&saved.expect("saved")), true);
    }
    let order = ["codex", "claude", "agy"].map(str::to_owned);
    set_order(&ctx, order.to_vec()).expect("settings written");

    let ov = get(&ctx).expect("overview");
    for (id, _, last4) in KEYS {
        let row = (ov.board.conns.iter()).find(|r| r.id == id).expect("row");
        let shown = (row.direct, row.key_last4.as_deref());
        assert_eq!(shown, (true, (id != OPENROUTER).then_some(last4)), "{id}");
    }
    assert_clean("settings_get", &wire(&ov), true);

    for (id, key, _) in KEYS {
        let bad = format!("{key} x");
        let err = match id {
            OPENROUTER => keys::save_login(id, &bad).expect_err("bad login key"),
            _ => save_key(&ctx, id, &bad).expect_err("bad key"),
        };
        assert_clean_err(id, &err);
    }
    let err = save_key(&ctx, OPENROUTER, KEYS[3].1).expect_err("not a key conn");
    assert_clean_err("save_key openrouter", &err);

    assert!(f.dir.join("settings.json").is_file());
    for entry in std::fs::read_dir(&f.dir).expect("data dir") {
        let path = entry.expect("dir entry").path();
        if path.is_file() {
            let bytes = std::fs::read(&path).expect("read data file");
            assert_clean(&path.display().to_string(), &bytes, false);
        }
    }
    for (id, _, _) in KEYS {
        keys::delete(id).expect("cleanup");
    }
}
