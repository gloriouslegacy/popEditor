use super::*;
use crate::ai::keys::KeyState;
use crate::ai::{Login, Plan, StatusRow};
use popeditor_core::{design_warnings, fit_to, layout_differs, validate_design, ElementKind};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

const BUILTIN: &str = include_str!("../../resources/templates/builtin.json");

/// 1080×1920, 로고·필수 문구 없음.
pub(super) fn preset() -> Preset {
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

fn builtins() -> Vec<Template> {
    serde_json::from_str(BUILTIN).unwrap()
}

/// 상태 캐시·설정 값. claude 는 계정 로그인(`login`)에 키 저장됨, codex 는 로그인됨.
pub(super) struct Env {
    rows: Vec<StatusRow>,
    order: Vec<String>,
    auth: BTreeMap<String, AuthKind>,
    keys: BTreeMap<String, KeyState>,
}

impl Env {
    pub(super) fn new(login: Login) -> Self {
        let row = |id, login| StatusRow {
            id,
            installed: true,
            login,
            plan: Plan::Paid,
            image_input: true,
        };
        let ids = ["claude", "codex"];
        Self {
            rows: vec![row("claude", login), row("codex", Login::LoggedIn)],
            order: ids.map(String::from).to_vec(),
            auth: ids.map(|id| (id.to_owned(), AuthKind::Account)).into(),
            keys: [("claude".to_owned(), KeyState::Readable)].into(),
        }
    }

    pub(super) fn p(&self) -> Providers<'_> {
        Providers {
            rows: &self.rows,
            order: &self.order,
            auth: &self.auth,
            keys: &self.keys,
        }
    }
}

/// 대역의 응답 하나.
enum Reply {
    /// 요청한 템플릿 뼈대로 시안 `n` 개(i 번째는 x 를 60px·i 만큼 옮김). `broken` 번째는 요소 없음.
    Designs(usize, Option<usize>),
    Text(&'static str),
    Fail(ai_run::Cause),
}

/// 실행마다 받은 값.
struct Seen {
    provider: String,
    auth: AuthKind,
    schema: String,
}

/// `Run` 대역: 차례대로 답하고 받은 입력을 적는다. `cancel_on_first` 면 첫 실행 중 취소 플래그를 세운다.
struct Fake {
    replies: Vec<Reply>,
    seen: RefCell<Vec<Seen>>,
    cancel_on_first: bool,
}

impl Fake {
    fn new(replies: Vec<Reply>) -> Self {
        Self {
            replies,
            seen: RefCell::new(Vec::new()),
            cancel_on_first: false,
        }
    }

    fn calls(&self) -> usize {
        self.seen.borrow().len()
    }

    fn reply(&self, input: &RunInput) -> Result<String, RunError> {
        let mut seen = self.seen.borrow_mut();
        seen.push(Seen {
            provider: input.provider.clone(),
            auth: input.auth,
            schema: input.schema.clone(),
        });
        if self.cancel_on_first {
            input.cancel.store(true, Ordering::SeqCst);
        }
        match &self.replies[seen.len() - 1] {
            Reply::Designs(n, broken) => Ok(designs(&input.stdin, *n, *broken)),
            Reply::Text(text) => Ok((*text).to_owned()),
            Reply::Fail(cause) => Err(RunError {
                provider: "Claude",
                cause: cause.clone(),
                why: None,
            }),
        }
    }
}

/// stdin 문서의 `<data>` 템플릿 뼈대(와이어 모양)를 그대로 채운 응답.
pub(super) fn designs(stdin: &str, n: usize, broken: Option<usize>) -> String {
    let (_, rest) = stdin.split_once("<data>\n").unwrap();
    let (body, _) = rest.split_once("\n</data>").unwrap();
    let data: Value = serde_json::from_str(body).unwrap();
    let ids = data["designs"].as_array().unwrap();
    let list: Vec<Value> = (0..n)
        .map(|i| {
            let id = &ids[i % ids.len()];
            let mut elements = data["templates"][id.as_str().unwrap()]["elements"].clone();
            for el in elements.as_array_mut().unwrap() {
                el["x"] = json!(el["x"].as_i64().unwrap() + 60 * i as i64);
            }
            if broken == Some(i) {
                elements = json!([]);
            }
            json!({ "template": id, "background": "#FFFFFF", "elements": elements })
        })
        .collect();
    json!({ "designs": list }).to_string()
}

fn template(id: &str) -> Template {
    builtins().into_iter().find(|t| t.id == id).unwrap()
}

/// 기본값: 자동 제공자·기본 10종 자동 배정·3안·첨부 없음.
pub(super) fn request(p: &Preset) -> Request<'_> {
    Request {
        preset: p,
        templates: builtins(),
        chosen: None,
        count: 3,
        prompt: "봄 시즌 세일 30%",
        attachments: &[],
        provider: AUTO,
        auth_override: None,
        choices: BTreeMap::new(),
        choice: None,
        seed: 0x1234_5678_9abc_def0,
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

fn go(env: &Env, req: Request, fake: &Fake) -> (Result<Generated, Failure>, Vec<Progress>) {
    let mut events = Vec::new();
    let run = |input: &RunInput| fake.reply(input);
    let result = generate(req, &env.p(), &run, &mut |e| events.push(e));
    (result, events)
}

fn ok(result: Result<Generated, Failure>) -> Generated {
    match result {
        Ok(g) => g,
        Err(f) => panic!("{f:?}"),
    }
}

fn ids(g: &Generated) -> Vec<&str> {
    g.designs.iter().map(|v| v.template_id.as_str()).collect()
}

fn failed(cause: Cause, code: ErrorCode, params: &[(&str, &str)]) -> Option<Failure> {
    Some(Failure::Failed(
        "claude",
        cause,
        AppError::new(code, params),
    ))
}

const STARTED: Progress = Progress::Started("claude");

#[test]
fn t5_1_three_designs_from_different_portrait_templates() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let fake = Fake::new(vec![Reply::Designs(3, None)]);
    let (result, events) = go(&env, request(&p), &fake);
    let g = ok(result);
    assert_eq!((g.provider, g.designs.len()), ("claude", 3));
    let mut unique = ids(&g);
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 3, "{:?}", ids(&g));
    for v in &g.designs {
        assert!(v.template_id.ends_with("-portrait"), "{}", v.template_id);
        assert!(!v.template_name.is_empty() && !v.image_as_text);
        assert_eq!((v.design.canvas.w, v.design.canvas.h), (1080, 1920));
        assert!(validate_design(&v.design, &p).is_empty());
        assert_eq!(v.warnings, design_warnings(&v.design, &p));
    }
    assert_eq!((events, fake.calls()), (vec![STARTED], 1));
}

#[test]
fn t5_2_count_outside_1_to_4_is_refused_before_running() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    for count in [0, 5] {
        let fake = Fake::new(Vec::new());
        let (result, events) = go(
            &env,
            Request {
                count,
                ..request(&p)
            },
            &fake,
        );
        let params = [("field", "count"), ("min", "1"), ("max", "4")];
        let want = Failure::Refused(AppError::new(ErrorCode::Range, &params));
        assert_eq!(result.err(), Some(want), "{count}");
        assert_eq!((events.len(), fake.calls()), (0, 0));
    }
    for count in [1, 4] {
        let fake = Fake::new(vec![Reply::Designs(count, None)]);
        let g = ok(go(
            &env,
            Request {
                count,
                ..request(&p)
            },
            &fake,
        )
        .0);
        assert_eq!(g.designs.len(), count);
        let mut unique = ids(&g);
        unique.dedup();
        assert_eq!(unique.len(), count);
    }
}

#[test]
fn t5_5_one_failed_design_of_three_is_partial_success() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let fake = Fake::new(vec![Reply::Designs(3, Some(1))]);
    let g = ok(go(&env, request(&p), &fake).0);
    assert_eq!((g.designs.len(), fake.calls()), (2, 1));
    let full = ok(go(&env, request(&p), &Fake::new(vec![Reply::Designs(3, None)])).0);
    let want = [ids(&full)[0], ids(&full)[2]];
    assert_eq!(ids(&g), want);
}

#[test]
fn designs_beyond_the_requested_count_are_cut_from_the_end() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let fake = Fake::new(vec![Reply::Designs(5, None)]);
    let req = Request {
        chosen: Some(template("builtin-sale-portrait")),
        ..request(&p)
    };
    let g = ok(go(&env, req, &fake).0);
    assert_eq!(g.designs.len(), 3);
    let x = |i: usize| g.designs[i].design.elements[0].x;
    // 앞 세 안(0·60·120px 옮긴 것)이 남는다.
    assert_eq!((x(1) - x(0), x(2) - x(0)), (60, 120));
}

#[test]
fn t6_3_bad_format_is_asked_again_once_then_succeeds() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let envelope = Reply::Fail(ai_run::Cause::Cli(RunErrorKind::BadEnvelope));
    for first in [Reply::Text("죄송합니다. 다시 말씀해 주세요."), envelope] {
        let fake = Fake::new(vec![first, Reply::Designs(3, None)]);
        let (result, events) = go(&env, request(&p), &fake);
        assert_eq!(ok(result).designs.len(), 3);
        assert_eq!(events, [STARTED, Progress::Retrying]);
        assert_eq!(fake.calls(), 2);
    }
}

#[test]
fn t6_3_second_bad_format_is_bad_response() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let want = failed(
        Cause::BadResponse,
        ErrorCode::BadResponse,
        &[("provider", "Claude")],
    );
    let all_broken = || Reply::Designs(1, Some(0));
    let cases = [
        [Reply::Text("{\"designs\": 3}"), Reply::Text("")],
        [all_broken(), all_broken()],
    ];
    for replies in cases {
        let fake = Fake::new(replies.into());
        let (result, events) = go(
            &env,
            Request {
                count: 1,
                ..request(&p)
            },
            &fake,
        );
        assert_eq!(result.err(), want);
        assert_eq!((events.len(), fake.calls()), (2, 2));
    }
}

#[test]
fn other_failures_are_not_asked_again_and_keep_their_cause() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let claude = [("provider", "Claude")];
    let limit = ai_run::Cause::Cli(RunErrorKind::Limit);
    for (cause, want) in [
        (
            ai_run::Cause::Timeout,
            failed(Cause::Timeout, ErrorCode::Timeout, &claude),
        ),
        (
            ai_run::Cause::KeyRead,
            failed(Cause::KeyRead, ErrorCode::KeyRead, &claude),
        ),
        (limit, failed(Cause::Limit, ErrorCode::Limit, &claude)),
        (
            ai_run::Cause::Cancelled,
            failed(Cause::Cancelled, ErrorCode::Cancelled, &[]),
        ),
    ] {
        let fake = Fake::new(vec![Reply::Fail(cause)]);
        assert_eq!(go(&env, request(&p), &fake).0.err(), want);
        assert_eq!(fake.calls(), 1);
    }
}

#[test]
fn cancel_between_attempts_skips_the_retry() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let mut fake = Fake::new(vec![Reply::Text("잡음"), Reply::Designs(3, None)]);
    fake.cancel_on_first = true;
    let (result, events) = go(&env, request(&p), &fake);
    assert_eq!(
        result.err(),
        failed(Cause::Cancelled, ErrorCode::Cancelled, &[])
    );
    assert_eq!((events, fake.calls()), (vec![STARTED], 1));
}

#[test]
fn t5_8_chosen_template_gives_variants_of_that_template() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let chosen = template("builtin-event-portrait");
    let req = Request {
        chosen: Some(template(&chosen.id)),
        ..request(&p)
    };
    let fake = Fake::new(vec![Reply::Designs(3, None)]);
    let g = ok(go(&env, req, &fake).0);
    assert_eq!(ids(&g), [chosen.id.as_str(); 3]);
    // 요소 구성(종류·role 순서)은 템플릿과 같고, 배치는 안마다 5% 이상 다르다.
    let shape = |d: &Design| -> Vec<String> {
        let kinds = d
            .elements
            .iter()
            .filter(|e| !matches!(e.kind, ElementKind::Image(_)));
        kinds
            .map(|e| format!("{:?}", (std::mem::discriminant(&e.kind), &e.role)))
            .collect()
    };
    let fitted = fit_to(chosen.design, p.w, p.h);
    for v in &g.designs {
        assert_eq!(shape(&v.design), shape(&fitted));
        assert_eq!(v.template_name, chosen.name);
    }
    let d = |i: usize| &g.designs[i].design;
    assert!(layout_differs(d(0), d(1)) && layout_differs(d(1), d(2)));
}

#[test]
fn resolve_and_run_use_the_same_auth_and_auto_rejects_override() {
    let (p, env) = (preset(), Env::new(Login::Expired));
    let key = Some(AuthKind::ApiKey);
    // 계정 로그인 만료라도 "API 키로 재시도"는 키로 판정하고 키로 실행한다.
    let fake = Fake::new(vec![Reply::Designs(3, None)]);
    let named = Request {
        provider: "claude",
        auth_override: key,
        ..request(&p)
    };
    assert_eq!(ok(go(&env, named, &fake).0).provider, "claude");
    let seen = fake.seen.borrow();
    assert_eq!(
        (seen[0].provider.as_str(), seen[0].auth),
        ("claude", AuthKind::ApiKey)
    );
    // 자동이면 설정 값(계정)으로 판정해 codex 로, 같은 값으로 실행한다.
    let fake = Fake::new(vec![Reply::Designs(3, None)]);
    assert_eq!(ok(go(&env, request(&p), &fake).0).provider, "codex");
    assert_eq!(fake.seen.borrow()[0].auth, AuthKind::Account);
    // 자동 + API 키 재시도, 지정 제공자 사용 불가는 실행하지 않는다.
    let refused = [
        Request {
            auth_override: key,
            ..request(&p)
        },
        Request {
            provider: "claude",
            ..request(&p)
        },
    ];
    let codes = ["E_REQUIRED", "E_PROVIDER_UNUSABLE"];
    for (req, code) in refused.into_iter().zip(codes) {
        let fake = Fake::new(Vec::new());
        let (result, events) = go(&env, req, &fake);
        let Some(Failure::Refused(e)) = result.err() else {
            panic!("{code}")
        };
        assert!(e.to_string().starts_with(code), "{e}");
        assert_eq!((events.len(), fake.calls()), (0, 0));
    }
}

#[test]
fn schema_goes_to_argv_as_one_line() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let fake = Fake::new(vec![Reply::Designs(3, None)]);
    ok(go(&env, request(&p), &fake).0);
    let schema = &fake.seen.borrow()[0].schema;
    assert!(!schema.contains('\n') && !schema.contains('\r'));
    let parse = |s: &str| serde_json::from_str::<Value>(s).unwrap();
    assert_eq!(parse(schema), parse(prompt::SCHEMA));
}

type Line = (log::Level, String, String);

thread_local! {
    static LINES: RefCell<Option<Vec<Line>>> = const { RefCell::new(None) };
}

/// 모으는 중인 스레드의 로그(레벨·target·메시지)만 담는 기록기(테스트 바이너리에 한 번 설치).
struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, r: &log::Record) {
        let line = (r.level(), r.target().to_owned(), r.args().to_string());
        LINES.with(|l| l.borrow_mut().as_mut().map(|v| v.push(line)));
    }
    fn flush(&self) {}
}

fn captured(f: impl FnOnce()) -> Vec<Line> {
    static INSTALL: std::sync::Once = std::sync::Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&Capture).expect("the only logger in lib tests");
        log::set_max_level(log::LevelFilter::Debug);
    });
    LINES.with(|l| *l.borrow_mut() = Some(Vec::new()));
    f();
    LINES.with(|l| l.borrow_mut().take()).unwrap_or_default()
}

#[test]
fn partial_success_warns_once_per_dropped_design_without_raw_text() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let fake = Fake::new(vec![Reply::Designs(3, Some(1))]);
    let lines = captured(|| assert_eq!(ok(go(&env, request(&p), &fake).0).designs.len(), 2));
    let dropped: Vec<_> = lines.iter().filter(|l| l.2.contains("reason=")).collect();
    assert_eq!(dropped.len(), 1, "{lines:?}");
    assert_eq!((dropped[0].0, &*dropped[0].1), (log::Level::Warn, "jobs"));
    let want = "design=2 dropped reason=\"no usable elements\"";
    assert_eq!(dropped[0].2, want);
}

#[test]
fn bad_format_response_is_logged_only_up_to_2_kib() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let long: &'static str = "가".repeat(2000).leak();
    let fake = Fake::new(vec![Reply::Text(long), Reply::Text(long)]);
    let lines = captured(|| assert!(go(&env, request(&p), &fake).0.is_err()));
    let wire: Vec<_> = lines.iter().filter(|l| l.1 == "ai_wire").collect();
    assert_eq!(wire.len(), 2, "{lines:?}");
    // 3바이트 글자라 2048 바이트 안의 682 자까지, DEBUG 로만.
    for (level, _, msg) in wire {
        assert_eq!(*level, log::Level::Debug);
        assert_eq!(msg.matches('가').count(), 682, "{msg}");
    }
}
