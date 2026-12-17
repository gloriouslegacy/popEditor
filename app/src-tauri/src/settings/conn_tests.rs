// settings 연결 명령 테스트(commands_tests.rs 의 하위 모듈 — Fixture·FakeKeys·FakeStatus 를 같이 쓴다).
// T12.25 우선순위·쓰지 않음·연결별 모델 저장 뒤 get 반영 / T12.26 저장 경계 E_FORMAT / 상태 9종·배지 DTO.
use super::super::conn_commands::{board_dto, set_default, set_enabled, Shown};
use super::super::dto::{self, ConnRowDto};
use super::super::model_commands::set_model;
use super::*;
use crate::ai::conn::CONNS;
use crate::ai::{catalog, fetched, SubState};
use serde_json::json;

fn conn<'a>(ov: &'a AiOverview, id: &str) -> &'a ConnRowDto {
    let conns = &ov.board.conns;
    conns.iter().find(|r| r.id == id).expect("conn row")
}

/// (배지 상태, 자동 대상).
fn badge(ov: &AiOverview) -> (&'static str, Option<&'static str>) {
    (ov.board.conn_badge.state, ov.board.auto)
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn order_err() -> AppError {
    format_error("order", r#"["claude","codex","agy"]"#)
}

fn cli(id: &'static str, installed: bool, login: Login, plan: Plan) -> StatusRow {
    StatusRow {
        id,
        installed,
        login,
        plan,
        image_input: true,
    }
}

type View = (Option<&'static str>, Option<&'static str>, bool, bool);

/// (상태, 점, 자동 후보, 직접 선택).
fn view(ov: &AiOverview, id: &str) -> View {
    let r = conn(ov, id);
    (r.state, r.lamp, r.auto, r.direct)
}

/// 구독 행 기대값: 상태·점, 자동·직접은 `connected` 만 예.
fn sub(state: &'static str, lamp: &'static str) -> View {
    let ok = state == "connected";
    (Some(state), Some(lamp), ok, ok)
}

/// T12.25: 우선순위·쓰지 않음·연결별 모델(CLI·HTTP) 저장 → 응답과 재시작(새 Store) 뒤 get 에 같은 값.
#[test]
fn t12_25_order_disabled_models_saved_and_shown() {
    let f = Fixture::new("conn-t12-25");
    let order = ids(&["codex", "agy", "claude"]);
    let ov = set_order(&f.ctx(), order.clone()).expect("ordered");
    assert_eq!(ov.order, order);
    let ov = set_enabled(&f.ctx(), "agy", false).expect("disabled");
    assert_eq!(ov.board.disabled, ["agy"]);
    assert_eq!(view(&ov, "agy").0, Some("disabled"));
    let opus = Some("claude-opus-5-5");
    set_model(&f.ctx(), "claude", opus, Some("max")).expect("claude model");
    let neon = Some("gemini-4-neon");
    let ov = set_model(&f.ctx(), "google", neon, Some("medium")).expect("google");
    let google = serde_json::to_value(&conn(&ov, "google").choice).unwrap();
    assert_eq!(google["model"], json!(neon));
    assert_eq!(google["effort"], "medium");

    let reloaded = SettingsStore::load(&f.dir);
    let ctx = Ctx {
        store: &reloaded,
        ..f.ctx()
    };
    let ov = current(&ctx).expect("overview");
    assert_eq!((&ov.order, &ov.board.disabled), (&order, &ids(&["agy"])));
    let dots: Vec<_> = ov.board.conn_badge.dots.iter().map(|d| d.id).collect();
    assert_eq!(dots, order, "badge dots follow order");
    let claude = &conn(&ov, "claude").choice;
    let effort = claude.effort.map(|e| e.as_str());
    assert_eq!((claude.model, effort), (opus, Some("max")));
    assert_eq!(conn(&ov, "google").choice.model, neon);

    let ov = set_enabled(&ctx, "agy", true).expect("enabled again");
    assert!(ov.board.disabled.is_empty());
    assert_eq!(view(&ov, "agy").0, Some("checking"));
    assert!(SettingsStore::load(&f.dir).get().disabled.is_empty());
}

/// T12.26: 우선순위는 구독 3개 정확히 한 번씩, 쓰지 않음은 구독만 — 어기면 E_FORMAT(INFO)·파일을 쓰지 않음.
#[test]
fn t12_26_order_and_enabled_boundary() {
    let f = Fixture::new("conn-t12-26");
    let bad = [
        ids(&["claude", "claude", "agy"]),
        ids(&["claude", "codex"]),
        ids(&["claude", "codex", "x"]),
        ids(&["claude", "codex", "anthropic"]),
        ids(&["claude", "codex", "agy", "agy"]),
        ids(&["claude", "codex", "agy", "openrouter"]),
        ids(&["claude", "chatgpt", "codex", "agy"]),
        vec![],
    ];
    for order in bad {
        let err = set_order(&f.ctx(), order.clone()).expect_err("rejected");
        assert_eq!(err, order_err(), "{order:?}");
        assert_eq!(err.level(), Level::Info);
    }
    for id in ["anthropic", "openrouter", "x", ""] {
        let err = set_enabled(&f.ctx(), id, false).expect_err("not a subscription");
        assert_eq!(err, format_error("provider", "claude"), "{id}");
    }
    assert_eq!(f.file(), "", "nothing written");
    f.break_dir();
    let err = set_enabled(&f.ctx(), "codex", false).expect_err("write fails");
    assert_eq!(err, save_failed());
    assert!(f.store.get().disabled.is_empty(), "memory kept on E_SAVE");
}

/// T12.26: set_model 은 연결 7종 — CLI 3종은 지금 규칙, HTTP 연결은 그 연결의 고정 목록 모델·공통 강도만.
#[test]
fn t12_26_set_model_seven_connections() {
    let f = Fixture::new("conn-model");
    let c = f.ctx();
    let ok = [
        ("claude", Some("claude-haiku-5-5"), Some("low")),
        ("codex", Some("gpt-6.3-astra"), Some("max")),
        ("agy", None, None),
        ("anthropic", Some("claude-fable-5-2"), Some("xhigh")),
        ("openai", None, Some("high")),
        ("google", Some("gemini-4-carbon"), Some("high")),
        ("openrouter", Some("google/gemma-4-31b-it:free"), None),
    ];
    for (id, model, effort) in ok {
        let ov = set_model(&c, id, model, effort).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(conn(&ov, id).choice.model, model, "{id}");
    }
    let model_err = format_error("model", "L_AI_MODEL_DEFAULT");
    let effort_err = format_error("effort", "low");
    let no_effort = format_error("effort", "null");
    let bad = [
        ("anthropic", Some("claude-x"), Some("low"), &model_err),
        ("openrouter", Some("meta/muse-ember-1.1"), None, &model_err),
        ("google", Some("gemini-4-neon"), Some("max"), &effort_err),
        ("anthropic", None, None, &effort_err),
        ("codex", None, None, &effort_err),
        ("codex", Some("gpt-6.2-sol"), Some("low"), &model_err),
        ("openrouter", None, Some("low"), &no_effort),
    ];
    let before = f.file();
    for (id, model, effort, want) in bad {
        let err = set_model(&c, id, model, effort).expect_err("rejected");
        assert_eq!(&err, want, "{id} {model:?} {effort:?}");
    }
    let unknown = format_error("id", "claude");
    for id in ["auto", "gemini", "chatgpt", "ANTHROPIC", ""] {
        let err = set_model(&c, id, None, None).expect_err("unknown id");
        assert_eq!(err, unknown, "{id}");
    }
    assert_eq!(f.file(), before, "rejections write nothing");
}

/// T22.1(백엔드): 기본 AI 저장 → 개요 `default` → 새 Store 로 다시 읽어도 유지 · null 은 지움 · 7종 밖 E_FORMAT
/// (파일 그대로) · 쓸 수 없는 연결도 저장 · E_SAVE 면 메모리 이전 값.
#[test]
fn t22_1_set_default_saved_and_shown() {
    let f = Fixture::new("conn-t22-1");
    let ov = set_default(&f.ctx(), Some("anthropic")).expect("unusable conn accepted");
    assert_eq!(ov.default.as_deref(), Some("anthropic"));
    assert!(!conn(&ov, "anthropic").direct, "no key saved");
    let ov = set_default(&f.ctx(), Some("codex")).expect("saved");
    assert_eq!(serde_json::to_value(&ov).unwrap()["default"], "codex");
    let reloaded = SettingsStore::load(&f.dir);
    let ctx = Ctx {
        store: &reloaded,
        ..f.ctx()
    };
    assert_eq!(current(&ctx).unwrap().default.as_deref(), Some("codex"));

    let before = f.file();
    for id in ["auto", "chatgpt", "", "CODEX", "x"] {
        let err = set_default(&f.ctx(), Some(id)).expect_err("not a connection");
        assert_eq!(err, format_error("provider", "claude"), "{id:?}");
        assert_eq!(err.level(), Level::Info);
    }
    assert_eq!(f.file(), before, "rejections write nothing");

    let ov = set_default(&f.ctx(), None).expect("cleared");
    assert_eq!(serde_json::to_value(&ov).unwrap()["default"], json!(null));
    assert_eq!(SettingsStore::load(&f.dir).get().default_ai, None);

    set_default(&f.ctx(), Some("google")).expect("saved");
    f.break_dir();
    let err = set_default(&f.ctx(), Some("agy")).expect_err("write fails");
    assert_eq!(err, save_failed());
    assert_eq!(f.store.get().default_ai.as_deref(), Some("google"));
}

/// 키 명령은 API 키 연결 id 도 받고(끝 4자리는 그 연결 행에), 키를 갖지 않는 연결 id 는 E_FORMAT.
#[test]
fn key_commands_take_key_connection_ids() {
    let f = Fixture::new("conn-keys");
    let saved = [
        ("anthropic", "sk-conn-a1b2"),
        ("openai", "sk-conn-c3d4"),
        ("google", "g-conn-e5f6"),
    ];
    for (id, key) in saved {
        let ov = save_key(&f.ctx(), id, key).expect("saved");
        let r = conn(&ov, id);
        let want = (Some(&key[key.len() - 4..]), true, false);
        assert_eq!((r.key_last4.as_deref(), r.direct, r.auto), want);
    }
    let ov = delete_key(&f.ctx(), "google").expect("deleted");
    let r = conn(&ov, "google");
    assert_eq!((r.key_last4.as_deref(), r.direct), (None, false));
    let unknown = format_error("id", "anthropic");
    for id in ["chatgpt", "openrouter", "x"] {
        let err = save_key(&f.ctx(), id, "sk-conn-0000").expect_err("no key");
        assert_eq!(err, unknown, "{id}");
        assert_eq!(delete_key(&f.ctx(), id).expect_err("no key"), unknown);
    }
    let wire = serde_json::to_string(&current(&f.ctx()).unwrap()).unwrap();
    assert!(!wire.contains("sk-conn"), "{wire}");
}

/// 상태 9종·점·자동/직접·배지가 DTO 에 실린다(첫 확인 전 → 확인 뒤 → 쓰지 않음).
#[test]
fn board_states_and_badge_in_dto() {
    let f = Fixture::new("conn-board");
    let status = FakeStatus::default();
    let ctx = Ctx {
        cache: &status,
        ..f.ctx()
    };
    let ov = current(&ctx).expect("before first check");
    assert_eq!(badge(&ov), ("checking", None));
    assert_eq!(view(&ov, "claude"), sub("checking", "gray"));
    assert_eq!(view(&ov, "anthropic"), (None, None, false, false));

    *status.rows.lock().unwrap() = Some(vec![
        cli("claude", true, Login::LoggedIn, Plan::Free),
        cli("codex", true, Login::LoggedIn, Plan::Unknown),
        cli("agy", true, Login::CheckFailed, Plan::Unknown),
    ]);
    let ov = current(&ctx).expect("checked");
    assert_eq!(view(&ov, "claude"), sub("freeBlocked", "red"));
    assert_eq!(view(&ov, "codex"), sub("connected", "green"));
    assert_eq!(view(&ov, "agy"), sub("checkFailed", "red"));
    assert_eq!(badge(&ov), ("conn", Some("codex")));
    let wire = serde_json::to_value(&ov).unwrap();
    let dots = json!([
        {"id": "claude", "lamp": "red"}, {"id": "codex", "lamp": "green"},
        {"id": "agy", "lamp": "red"},
    ]);
    assert_eq!(wire["connBadge"], json!({"state": "conn", "dots": dots}));
    assert_eq!(wire["auto"], "codex");
    assert_eq!(wire["keyLocked"], false);
    let ids: Vec<_> = ov.board.conns.iter().map(|r| r.id).collect();
    let subs = ["claude", "codex", "agy"];
    let rest = ["anthropic", "openai", "google", "openrouter"];
    assert_eq!(ids, [&subs[..], &rest].concat());
    let all = json!(["low", "medium", "high", "xhigh", "max"]);
    let codex = json!({
        "id": "codex", "group": "sub", "transport": "cli", "state": "connected", "lamp": "green",
        "auto": true, "direct": true, "keyLast4": null, "keyLocked": false, "imageInput": true,
        "choice": {
            "model": "gpt-6-luna", "cliDefault": false, "effort": "medium",
            "models": ["gpt-6-luna", "gpt-6.2-astra", "gpt-6.3-astra"],
            "efforts": all,
            "effortsByModel": {"gpt-6-luna": all, "gpt-6.2-astra": all, "gpt-6.3-astra": all},
            "shorts": {"gpt-6-luna": "Luna", "gpt-6.2-astra": "Astra", "gpt-6.3-astra": "6.3 Astra"},
        },
    });
    assert_eq!(wire["conns"][1], codex);
    assert_eq!(wire["conns"][6]["group"], "free");

    *status.rows.lock().unwrap() = Some(vec![
        cli("claude", false, Login::LoggedOut, Plan::Unknown),
        cli("codex", true, Login::Expired, Plan::Unknown),
        cli("agy", true, Login::LoggedIn, Plan::Free),
    ]);
    let ov = set_enabled(&ctx, "agy", false).expect("disabled");
    assert_eq!(view(&ov, "claude"), sub("notInstalled", "gray"));
    assert_eq!(view(&ov, "codex"), sub("loginNeeded", "gray"));
    assert_eq!(view(&ov, "agy"), sub("disabled", "gray"));
    assert_eq!(badge(&ov), ("none", None));
}

/// F12 칩·팝업: CLI·HTTP 연결 행의 `choice.shorts` = 카탈로그 짧은 이름, 조회 모델 ID 는 없음(화면이 ID 를 씀).
#[test]
fn choice_shorts_are_catalog_short_names_only() {
    fetched::put("openai", vec!["gpt-7-zeta".into()]).expect("openai registry");
    let wire = serde_json::to_value(current(&Fixture::new("conn-shorts").ctx()).unwrap()).unwrap();
    for (i, c) in CONNS.iter().enumerate() {
        let want: serde_json::Map<_, _> = (catalog::models(c.id).iter())
            .map(|m| (m.id.to_owned(), json!(m.short)))
            .collect();
        let got = &wire["conns"][i]["choice"]["shorts"];
        assert_eq!(got, &json!(want), "{}", c.id);
    }
    let claude = &wire["conns"][0]["choice"]["shorts"];
    assert_eq!(claude["claude-opus-5-5"], "Opus");
    let openai = &wire["conns"][4]["choice"];
    let models = openai["models"].as_array().unwrap();
    assert!(models.contains(&json!("gpt-7-zeta")));
    assert_eq!(openai["shorts"]["gpt-6.2-sol"], "Sol");
    assert!(openai["shorts"].get("gpt-7-zeta").is_none());
}

/// 읽은 codex 목록이 있으면 `choice.models` 는 그 목록만, `shorts` 는 CLI 표시 이름(예비 고정 목록 짧은 이름 없음).
#[test]
fn codex_choice_is_read_list_only() {
    let named = [
        ("gpt-6-luna", "GPT-6-Luna"),
        ("gpt-5.6-luna", "GPT-5.6-Luna"),
    ];
    let named = named.map(|(i, n)| (i.to_owned(), Some(n.to_owned())));
    fetched::put_named("codex", named.to_vec()).expect("codex registry");
    let wire = serde_json::to_value(current(&Fixture::new("conn-codex").ctx()).unwrap()).unwrap();
    let codex = &wire["conns"][1]["choice"];
    assert_eq!(codex["models"], json!(["gpt-6-luna", "gpt-5.6-luna"]));
    let shorts = json!({"gpt-6-luna": "GPT-6-Luna", "gpt-5.6-luna": "GPT-5.6-Luna"});
    assert_eq!(codex["shorts"], shorts);
    assert_eq!(
        (&codex["model"], &codex["effort"]),
        (&json!("gpt-6-luna"), &json!("medium"))
    );
    assert_eq!(codex["cliDefault"], false);
}

/// 상태 9종·점 5색의 화면 문자열(로그인 중·구독이 아닌 방식은 P17·P23 이 입력을 채우면 나옴).
#[test]
fn nine_state_strings() {
    use SubState::*;
    let want = [
        (Checking, "checking", "gray"),
        (NotInstalled, "notInstalled", "gray"),
        (LoginNeeded, "loginNeeded", "gray"),
        (LoggingIn, "loggingIn", "blue"),
        (Connected, "connected", "green"),
        (NotSubscription, "notSubscription", "yellow"),
        (CheckFailed, "checkFailed", "red"),
        (FreeBlocked, "freeBlocked", "red"),
        (Disabled, "disabled", "gray"),
    ];
    for (s, state, lamp) in want {
        assert_eq!((dto::state_str(s), dto::lamp_str(s.lamp())), (state, lamp));
    }
}

/// T12.16: 키 연결의 보드 판정 — 키 Missing·Locked 면 사용 불가, Readable 이면 사용 가능.
#[test]
fn t12_16_key_connection_usable_only_when_readable() {
    use crate::ai::keys::KeyState::*;
    let prefs = SettingsStore::load(&Fixture::new("conn-keystate").dir).get();
    for (state, usable, locked) in [
        (Missing, false, false),
        (Locked, false, true),
        (Readable, true, false),
    ] {
        let shown = Shown::from([("anthropic", (state, None))]);
        let b = board_dto(&prefs, None, &shown, None);
        let r = (b.conns.iter()).find(|r| r.id == "anthropic").unwrap();
        assert_eq!((r.direct, r.key_locked), (usable, locked), "{state:?}");
    }
}

/// 키링 잠김 → keyLocked·그 연결 직접 선택 불가, 잠금 풀기 뒤 정상(T2.8 와 같은 잠김 흉내).
#[test]
fn locked_keyring_marks_key_connections() {
    let _store = keys::tests::store_lock();
    let f = Fixture::new("conn-locked");
    let ctx = Ctx {
        keys: &OsKeys,
        ..f.ctx()
    };
    save_key(&ctx, "anthropic", "sk-conn-lock-77ee").expect("saved");
    crate::platform::cred_test_lock(false);
    let ov = current(&ctx).expect("locked view");
    let r = conn(&ov, "anthropic");
    assert_eq!((ov.board.key_locked, r.key_locked), (true, true));
    assert_eq!((r.key_last4.as_deref(), r.direct), (None, false));
    crate::platform::cred_test_lock(true);
    let ov = unlock_keys(&ctx).expect("unlocked");
    let r = conn(&ov, "anthropic");
    let got = (ov.board.key_locked, r.key_last4.as_deref(), r.direct);
    assert_eq!(got, (false, Some("77ee"), true));
    delete_key(&ctx, "anthropic").expect("cleanup");
}
