// jobs 연결 종단 테스트(spec F12 완료 기준, P30a): 요청 → 연결 결정 → 실행(실제 ai::run 경로, 가짜 HTTP 서버·가짜 CLI)
// → 이벤트(결과·오류 코드·재시도 대상) → 사용량 쉼 해제를 연결 7종마다 끝까지 잇는다. 키링·실제 CLI·외부 네트워크는 쓰지 않는다.
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use popeditor_core::{Preset, Template};
use serde_json::value::{to_raw_value, RawValue};
use serde_json::{json, Value};

use super::commands::GenerateRequest;
use super::commands_edit::{accept_edit, run_edit, EditJobRequest};
use super::events::JobEvent;
use super::lifecycle::{run_job, Accepted, Inputs, ProviderInputs, Slot};
use super::JobStore;
use crate::ai::conn::{short_name, Transport, CONNS};
use crate::ai::fake_cli::{self, run_at, FakeServer, Step};
use crate::ai::keys::KeyState;
use crate::ai::run::{RunError, RunInput};
use crate::ai::usage::{Failure as UsageFailure, UsageCache};
use crate::ai::{self, Board, Login, Plan, StatusRow};
use crate::error::{AppError, ErrorCode};
use crate::redact;

const BUILTIN: &str = include_str!("../../resources/templates/builtin.json");
const NOTE: &str = include_str!("../../../shared/fixtures/design/v1/image-note.json");
const TEMPLATE: &str = "builtin-sale-portrait";
const TITLE: &str = "a1b2c3d4";
/// 시험용 키 표식(실제 키 형식이 아님). 끝 4자리 `4f2a` 만 화면·로그에 남아도 된다.
const KEY: &str = "p30a-e2e-SECRET-MARK-9c1d7b4f2a";
const MARK: &str = "SECRET-MARK";
const SUBS: [&str; 3] = ["claude", "codex", "agy"];
const KEYED: [&str; 4] = ["anthropic", "openai", "google", "openrouter"];
/// 가짜 CLI 성공 동작: 실행 직전에 쓴 봉투를 낸다.
const OK_CLI: &str = r#"cat "$(dirname "$0")/reply.txt""#;

type Steps = fn(&str, &str) -> Vec<Step>;

fn ok_http(conn: &str, payload: &str) -> Vec<Step> {
    vec![Step::stream(conn, payload)]
}

/// `keys::load` 대역: 읽을 때 가림 등록부에 올리는 것까지 같다(키링은 쓰지 않음).
fn key(_: &str) -> Result<Option<String>, AppError> {
    redact::register_secret(KEY);
    Ok(Some(KEY.to_owned()))
}

fn preset() -> Preset {
    serde_json::from_value(json!({
        "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
        "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
        "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
        "brand": { "logos": [], "colors": ["#E60012"],
            "titleFont": { "family": "Noto Serif KR", "weight": 900 },
            "bodyFont": { "family": "Pretendard", "weight": 400 },
            "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
        "safeMargin": { "top": 40, "bottom": 40, "left": 40, "right": 40 },
        "logoAnchor": "none"
    }))
    .unwrap()
}

/// 구독은 `logged` 만 로그인됨(나머지 로그아웃), 키링은 `keys` 만 읽을 수 있음(나머지 없음). 우선순위 claude → codex → agy.
fn board(logged: &[&str], keys: &[&str]) -> Board {
    let row = |id: &'static str| StatusRow {
        id,
        installed: true,
        login: match logged.contains(&id) {
            true => Login::LoggedIn,
            false => Login::LoggedOut,
        },
        plan: Plan::Paid,
        image_input: id != "agy",
    };
    let keys = (keys.iter()).map(|id| (id.to_string(), KeyState::Readable));
    ai::board(&ai::Inputs {
        rows: Some(&SUBS.map(row)),
        keys: &keys.collect(),
        non_sub: &[],
        logging_in: None,
        disabled: &[],
        order: &SUBS.map(String::from),
    })
}

fn all() -> Board {
    board(&SUBS, &KEYED)
}

/// stdin 문서의 `<data>` 템플릿 뼈대를 그대로 채운 생성 응답(시안 수 = 요청 수).
fn designs(stdin: &str) -> String {
    let (_, rest) = stdin.split_once("<data>\n").unwrap();
    let (body, _) = rest.split_once("\n</data>").unwrap();
    let data: Value = serde_json::from_str(body).unwrap();
    let ids = data["designs"].as_array().unwrap().iter();
    let list: Vec<Value> = ids
        .map(|id| {
            let elements = &data["templates"][id.as_str().unwrap()]["elements"];
            json!({ "template": id, "background": "#FFFFFF", "elements": elements })
        })
        .collect();
    json!({ "designs": list }).to_string()
}

/// 제목 글을 바꾸는 수정 응답(ops 한 개).
fn ops(_: &str) -> String {
    let set = json!({ "op": "set", "id": TITLE, "props": { "text": "봄 세일" },
        "element": null, "above": null });
    json!({ "ops": [set] }).to_string()
}

/// CLI 3종의 성공 출력 모양(claude 봉투·codex JSONL·agy stream-json result 줄).
fn envelope(id: &str, payload: &str) -> String {
    let out = match id {
        "claude" => json!({ "type": "result", "result": payload }),
        "codex" => json!({ "type": "item.completed",
            "item": { "type": "agent_message", "text": payload } }),
        _ => json!({ "event": "result", "result": { "status": "SUCCESS", "response": payload } }),
    };
    out.to_string()
}

/// 연결 하나의 가짜 실행. CLI 는 폴더의 가짜 CLI(응답 봉투는 실행 직전에 씀), HTTP 는 실행마다 `http` 시나리오의 가짜 서버.
struct Fake {
    id: &'static str,
    cli: Option<PathBuf>,
    reply: fn(&str) -> String,
    http: Steps,
    requests: RefCell<Vec<String>>,
    runs: Cell<usize>,
}

impl Fake {
    /// None = 이 OS 에서 가짜 CLI 를 쓸 수 없다(Windows `.cmd` 판은 단계 7).
    fn new(
        id: &'static str,
        tag: &str,
        reply: fn(&str) -> String,
        cli: &str,
        http: Steps,
    ) -> Option<Self> {
        let conn = CONNS.iter().find(|c| c.id == id).expect("known conn");
        let cli = match conn.transport {
            Transport::Cli => Some(fake_cli::write(&format!("e2e-{tag}-{id}"), id, cli)?),
            Transport::Http => None,
        };
        let (requests, runs) = (RefCell::default(), Cell::default());
        Some(Self {
            id,
            cli,
            reply,
            http,
            requests,
            runs,
        })
    }

    fn run(&self, input: &RunInput) -> Result<String, RunError> {
        self.runs.set(self.runs.get() + 1);
        let payload = (self.reply)(&input.stdin);
        let Some(dir) = &self.cli else {
            let server = FakeServer::start((self.http)(self.id, &payload));
            let got = run_at(&server.url("/"), input, key);
            self.requests.borrow_mut().extend(server.requests());
            return got;
        };
        std::fs::write(dir.join("reply.txt"), envelope(self.id, &payload)).unwrap();
        fake_cli::run_in(dir, input)
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        if let Some(dir) = self.cli.as_ref().filter(|_| !std::thread::panicking()) {
            std::fs::remove_dir_all(dir).expect("cleanup fake cli dir");
        }
    }
}

/// 그 연결이 401 로 사용량 조회를 쉬는 캐시와 조회 횟수(쉬는 중이라 1).
fn rested(id: &'static str) -> (UsageCache, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let fetch = move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(UsageFailure::Unauthorized)
    };
    let usage = UsageCache::fake_source(id, fetch, chrono::Utc::now);
    usage.get(id, false);
    (usage, calls)
}

/// 작업을 끝까지 돌려 이벤트 JSON 과, 끝난 뒤 다시 조회했을 때까지의 사용량 조회 횟수(쉼이 풀렸으면 2)를 돌려준다.
/// 송신 래퍼는 명령(commands·commands_edit)의 `resume_usage` 래퍼를 복제한 것이라 명령 쪽이 바뀌면 함께 고친다.
fn drive(fake: &Fake, job: impl FnOnce(&mut dyn FnMut(JobEvent))) -> (Vec<Value>, usize) {
    let (usage, calls) = rested(fake.id);
    let mut events = Vec::new();
    job(&mut |e: JobEvent| {
        e.resume_usage(&usage);
        events.push(serde_json::to_value(e).unwrap());
    });
    usage.get(fake.id, false);
    (events, calls.load(Ordering::SeqCst))
}

/// 생성 한 번(시안 1개·템플릿 직접 고름). 경계 검사는 commands_tests 몫이라 자리만 잡는다.
fn generate(provider: &str, board: Board, fake: &Fake) -> (Vec<Value>, usize) {
    let body = json!({ "presetId": "0123456789abcdef", "prompt": "봄 세일 30%",
        "templateId": TEMPLATE, "count": 1, "provider": provider });
    let req: GenerateRequest = serde_json::from_value(body).unwrap();
    let store = JobStore::new();
    let Slot { id, seed, cancel } = Slot::take(&store, "generate").expect("slot");
    let job = Accepted {
        id,
        prompt: "봄 세일 30%".to_owned(),
        attachments: Vec::new(),
        seed,
        cancel,
    };
    let all: Vec<Template> = serde_json::from_str(BUILTIN).unwrap();
    let inputs = Inputs {
        preset: preset(),
        templates: Vec::new(),
        chosen: all.into_iter().find(|t| t.id == TEMPLATE),
        board,
        choices: BTreeMap::new(),
        skills: Vec::new(),
    };
    let run = |input: &RunInput| fake.run(input);
    drive(fake, |emit| {
        run_job(&store, job, &req, Ok(inputs), &run, emit)
    })
}

/// 수정 한 번(제목 선택, 연결은 `fake.id`).
fn edit(board: Board, fake: &Fake) -> (Vec<Value>, usize) {
    let req = EditJobRequest {
        project_id: "abcdef0123456789".to_owned(),
        preset: to_raw_value(&preset()).unwrap(),
        design: RawValue::from_string(NOTE.to_owned()).unwrap(),
        message: "제목을 더 크게".to_owned(),
        selected: Some(TITLE.to_owned()),
        provider: fake.id.to_owned(),
        choice: None,
        skills: Vec::new(),
    };
    let store = JobStore::new();
    let job = accept_edit(&store, &req).expect("accepted");
    let inputs = ProviderInputs {
        board,
        choices: BTreeMap::new(),
    };
    let run = |input: &RunInput| fake.run(input);
    drive(fake, |emit| {
        run_edit(&store, job, &req, Ok((inputs, Vec::new())), &run, emit)
    })
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|e| e["type"].as_str().unwrap()).collect()
}

fn error(code: ErrorCode, params: &[(&str, &str)]) -> Value {
    serde_json::to_value(AppError::new(code, params)).unwrap()
}

/// 이름 붙은 오류(`{provider}` 하나 = 연결 이름 문구 키, F14).
fn named(code: ErrorCode, id: &'static str) -> Value {
    let conn = CONNS.iter().find(|c| c.id == id).unwrap();
    error(code, &[("provider", conn.label_key)])
}

/// 실패 이벤트 하나가 오류 `want`·재시도 대상 `retry`(None = 버튼 숨김)인지 본다.
fn assert_failed(event: &Value, want: &Value, retry: Option<&'static str>) {
    assert_eq!(event["type"], "failed", "{event}");
    assert_eq!(&event["error"], want, "{event}");
    let retry = retry.map(|id| json!({ "id": id, "name": short_name(id) }));
    assert_eq!(event["retryOther"], retry.unwrap_or(Value::Null), "{event}");
}

/// F12 완료 기준(직접 선택 실행): 연결 7종 각각 생성 started → done(그 연결·시안 1개), 실행 1회, 사용량 쉼 해제.
#[test]
fn f12_every_conn_generates_end_to_end() {
    assert_eq!(CONNS.len(), 7);
    for conn in &CONNS {
        let Some(fake) = Fake::new(conn.id, "gen", designs, OK_CLI, ok_http) else {
            return;
        };
        let (events, fetched) = generate(conn.id, all(), &fake);
        assert_eq!(kinds(&events), ["started", "done"], "{}", conn.id);
        assert_eq!(events[0]["provider"]["id"], conn.id);
        assert_eq!(events[1]["provider"]["id"], conn.id);
        assert_eq!(events[1]["designs"].as_array().map(Vec::len), Some(1));
        assert_eq!((fake.runs.get(), fetched), (1, 2), "{}", conn.id);
        let http = conn.transport == Transport::Http;
        assert_eq!(fake.requests.borrow().len(), usize::from(http));
    }
}

/// F12 완료 기준(수정): 연결 7종 각각 수정 started → edited(그 연결·건너뜀 0), 실행 1회, 사용량 쉼 해제.
#[test]
fn f12_every_conn_edits_end_to_end() {
    for conn in &CONNS {
        let Some(fake) = Fake::new(conn.id, "edit", ops, OK_CLI, ok_http) else {
            return;
        };
        let (events, fetched) = edit(all(), &fake);
        assert_eq!(kinds(&events), ["started", "edited"], "{}", conn.id);
        assert_eq!(events[1]["provider"]["id"], conn.id);
        assert_eq!(events[1]["skipped"], 0);
        assert_eq!(events[1]["changes"].as_array().map(Vec::len), Some(1));
        assert_eq!((fake.runs.get(), fetched), (1, 2), "{}", conn.id);
    }
}

/// T22.3(T12.1 대체): 자동 선택은 없다. 연결 7종을 모두 쓸 수 있어도 `"auto"`·빈 값은 E_NO_PROVIDER·실행 0회,
/// 고른 연결(claude)은 그대로 실행한다.
#[test]
fn t22_3_auto_or_empty_is_no_provider_and_named_runs() {
    let Some(claude) = Fake::new("claude", "auto", designs, OK_CLI, ok_http) else {
        return;
    };
    for provider in ["auto", ""] {
        let (events, fetched) = generate(provider, all(), &claude);
        assert_eq!(kinds(&events), ["failed"], "{provider:?}");
        assert_failed(&events[0], &error(ErrorCode::NoProvider, &[]), None);
        assert_eq!((claude.runs.get(), fetched), (0, 1));
    }
    let (events, fetched) = generate("claude", all(), &claude);
    assert_eq!(kinds(&events), ["started", "done"]);
    assert_eq!(events[1]["provider"]["id"], "claude");
    assert_eq!((claude.runs.get(), fetched), (1, 2));
}

/// T12.2·T12.18 백엔드 종단: HTTP 401·403 → E_KEY(키)·E_LOGIN(OpenRouter), 5xx → E_AI_BUSY, 연결 끊김 → E_NETWORK,
/// 429 재시도 소진 → E_LIMIT. 재시도 없는 상태는 요청 1회(429 는 3회), 실패는 쉼을 풀지 않고 재시도 대상은 첫 구독.
#[test]
fn t12_2_http_failures_reach_failed_event_codes() {
    let cases: [(&str, Steps, Value, usize); 6] = [
        (
            "anthropic",
            |_, _| vec![Step::status(401)],
            named(ErrorCode::Key, "anthropic"),
            1,
        ),
        (
            "openai",
            |_, _| vec![Step::status(403)],
            named(ErrorCode::Key, "openai"),
            1,
        ),
        (
            "openrouter",
            |_, _| vec![Step::status(401)],
            named(ErrorCode::Login, "openrouter"),
            1,
        ),
        (
            "google",
            |_, _| vec![Step::status(500)],
            named(ErrorCode::AiBusy, "google"),
            1,
        ),
        (
            "openai",
            |_, _| vec![Step::drop_conn()],
            error(ErrorCode::Network, &[]),
            1,
        ),
        (
            "openai",
            |_, _| vec![Step::status(429).header("Retry-After", "0"); 3],
            named(ErrorCode::Limit, "openai"),
            3,
        ),
    ];
    for (id, steps, want, sent) in cases {
        let fake = Fake::new(id, "http-fail", designs, OK_CLI, steps).unwrap();
        let (events, fetched) = generate(id, all(), &fake);
        assert_eq!(kinds(&events), ["started", "failed"], "{id}");
        assert_failed(&events[1], &want, Some("claude"));
        assert_eq!((fake.requests.borrow().len(), fetched), (sent, 1), "{id}");
    }
}

/// T12.3·T12.18 종단: 429(Retry-After)·503 뒤 같은 요청을 다시 보내 done(요청 2회).
#[test]
fn t12_3_rate_limit_and_busy_are_retried_then_done() {
    let cases: [(&str, Steps); 2] = [
        ("anthropic", |c, p| {
            let wait = Step::status(429).header("Retry-After", "1");
            vec![wait, Step::stream(c, p)]
        }),
        ("google", |c, p| vec![Step::status(503), Step::stream(c, p)]),
    ];
    for (id, steps) in cases {
        let fake = Fake::new(id, "retry", designs, OK_CLI, steps).unwrap();
        let (events, fetched) = generate(id, all(), &fake);
        assert_eq!(kinds(&events), ["started", "done"], "{id}");
        assert_eq!((fake.requests.borrow().len(), fetched), (2, 2), "{id}");
    }
}

/// CLI 로그인 필요(claude 문구·codex 401 문구·agy 종료 41) → E_LOGIN{provider}, 재시도 대상은 다음 구독.
#[test]
fn cli_login_needed_reaches_e_login() {
    let cases = [
        ("claude", fake_cli::fail(1, "Error: Not logged in"), "codex"),
        (
            "codex",
            fake_cli::fail(1, "ERROR: 401 Unauthorized"),
            "claude",
        ),
        ("agy", fake_cli::fail(41, "Error: no auth"), "claude"),
    ];
    for (id, action, retry) in cases {
        let Some(fake) = Fake::new(id, "login", designs, &action, ok_http) else {
            return;
        };
        let (events, fetched) = generate(id, all(), &fake);
        assert_eq!(kinds(&events), ["started", "failed"], "{id}");
        assert_failed(&events[1], &named(ErrorCode::Login, id), Some(retry));
        assert_eq!((fake.runs.get(), fetched), (1, 1), "{id}");
    }
}

/// F5 예외(T5.11 백엔드): 직접 고른 연결이 못 쓰면 다른 연결로 바꾸지 않고 E_PROVIDER_UNUSABLE{연결·상태 키}, 실행 0회.
/// T14.5: 이벤트 params 는 문구 키뿐이라 한글이 없다.
#[test]
fn direct_unusable_conn_refused_without_run() {
    let cases = [
        ("claude", "L_CONN_CLAUDE", "L_SUB_LOGIN_NEEDED"),
        ("anthropic", "L_CONN_ANTHROPIC", "L_AI_STATUS_KEY_MISSING"),
    ];
    for (id, provider, status) in cases {
        let Some(fake) = Fake::new(id, "unusable", designs, OK_CLI, ok_http) else {
            return;
        };
        let partial = board(&["codex", "agy"], &["openai", "google", "openrouter"]);
        let (events, _) = generate(id, partial, &fake);
        assert_eq!(kinds(&events), ["failed"], "{id}");
        let params = [("provider", provider), ("status", status)];
        let want = error(ErrorCode::ProviderUnusable, &params);
        assert_failed(&events[0], &want, None);
        let mut values = events[0]["error"]["params"].as_object().unwrap().values();
        assert!(values.all(|v| v.as_str().unwrap().is_ascii()));
        assert_eq!(fake.runs.get(), 0, "{id}");
    }
}

/// T12.21: claude 가 실패하면 재시도 대상은 다른 연결됨 구독 → 키 있는 API 키 연결(표 순서) → OpenRouter → 없음.
#[test]
fn t12_21_retry_other_follows_subscription_key_openrouter_order() {
    let login = fake_cli::fail(1, "Error: Not logged in");
    let Some(claude) = Fake::new("claude", "retry-other", designs, &login, ok_http) else {
        return;
    };
    let cases = [
        (all(), Some("codex")),
        (board(&["claude"], &KEYED), Some("anthropic")),
        (
            board(&["claude"], &["google", "openrouter"]),
            Some("google"),
        ),
        (board(&["claude"], &["openrouter"]), Some("openrouter")),
        (board(&["claude"], &[]), None),
    ];
    for (board, retry) in cases {
        let (events, _) = generate("claude", board, &claude);
        assert_failed(&events[1], &named(ErrorCode::Login, "claude"), retry);
    }
    assert_eq!(claude.runs.get(), 5);
}

#[path = "conn_leak_tests.rs"]
mod leak;
