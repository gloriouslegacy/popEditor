use super::*;
use crate::ai::keys::KeyState;
use crate::ai::run::{Cause as RunCause, RunError};
use crate::ai::{Login, Plan, RunErrorKind, StatusRow};
use crate::jobs::events::JobEvent;
use crate::jobs::Cause;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::sync::atomic::Ordering;

const NOTE: &str = include_str!("../../../shared/fixtures/design/v1/image-note.json");
/// fixture 첫 이미지의 자산 키(파일 이름 없이 해시만).
const KEY: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
const TITLE: &str = "a1b2c3d4";
const LOG_CHILD: &str = "POPEDITOR_EDIT_LOG_CHILD";

/// 1080×1920, 로고·필수 문구 없음.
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

/// 이미지(설명 있음)·로고 이미지·제목 3개. 이 프리셋으로 검증을 통과한다.
fn design() -> Design {
    let d: Design = serde_json::from_str(NOTE).unwrap();
    assert_eq!(validate_design(&d, &preset()), vec![]);
    d
}

/// claude·codex 둘 다 로그인됨, 계정 방식, claude 키 저장됨.
struct Env {
    rows: Vec<StatusRow>,
    order: Vec<String>,
    auth: BTreeMap<String, AuthKind>,
    keys: BTreeMap<String, KeyState>,
}

impl Env {
    fn new() -> Self {
        let row = |id| StatusRow {
            id,
            installed: true,
            login: Login::LoggedIn,
            plan: Plan::Paid,
            image_input: true,
        };
        let ids = ["claude", "codex"];
        Self {
            rows: ids.map(row).to_vec(),
            order: ids.map(String::from).to_vec(),
            auth: ids.map(|id| (id.to_owned(), AuthKind::Account)).into(),
            keys: [("claude".to_owned(), KeyState::Readable)].into(),
        }
    }

    fn p(&self) -> Providers<'_> {
        Providers {
            rows: &self.rows,
            order: &self.order,
            auth: &self.auth,
            keys: &self.keys,
        }
    }
}

/// 실행마다 받은 stdin·첨부 수·스키마.
type Seen = (String, usize, String);

/// `Run` 대역: 차례대로 답하고 받은 입력을 적는다.
struct Fake {
    replies: Vec<Result<String, RunCause>>,
    seen: RefCell<Vec<Seen>>,
}

impl Fake {
    fn new(replies: Vec<Result<String, RunCause>>) -> Self {
        let seen = RefCell::new(Vec::new());
        Self { replies, seen }
    }

    fn calls(&self) -> usize {
        self.seen.borrow().len()
    }
}

fn reply(ops: Value) -> Result<String, RunCause> {
    Ok(json!({ "ops": ops }).to_string())
}

fn set(id: &str, props: Value) -> Value {
    json!({ "op": "set", "id": id, "props": props, "element": null, "above": null })
}

fn remove(id: &str) -> Value {
    json!({ "op": "remove", "id": id, "props": null, "element": null, "above": null })
}

fn request<'a>(p: &'a Preset, d: &'a Design, message: &'a str) -> EditRequest<'a> {
    EditRequest {
        preset: p,
        design: d,
        selected: None,
        message,
        provider: "claude",
        auth_override: None,
        choices: BTreeMap::new(),
        choice: None,
        seed: 0x1234_5678_9abc_def0,
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

/// 수정 한 번 → (결과 이벤트 JSON, 결과, 진행 알림).
fn go(req: EditRequest, fake: &Fake) -> (Value, Result<(), Failure>, Vec<Progress>) {
    let env = Env::new();
    let run = |input: &RunInput| -> Result<String, RunError> {
        let mut seen = fake.seen.borrow_mut();
        let entry = (
            input.stdin.clone(),
            input.attachments.len(),
            input.schema.clone(),
        );
        seen.push(entry);
        let cause = match &fake.replies[seen.len() - 1] {
            Ok(text) => return Ok(text.clone()),
            Err(cause) => cause.clone(),
        };
        if cause == RunCause::Cancelled {
            input.cancel.store(true, Ordering::SeqCst);
        }
        let why = None;
        Err(RunError {
            provider: "Claude",
            cause,
            why,
        })
    };
    let mut events = Vec::new();
    let result = edit(req, &env.p(), &run, &mut |e| events.push(e));
    let summary = result.as_ref().map(|_| ()).map_err(|f| match f {
        Failure::Refused(e) => Failure::Refused(e.clone()),
        Failure::Failed(id, cause, e) => Failure::Failed(id, *cause, e.clone()),
    });
    let event = serde_json::to_value(JobEvent::edited(result, &env.p(), None)).unwrap();
    (event, summary, events)
}

const STARTED: Progress = Progress::Started("claude");

#[test]
fn t7_1_edit_gives_edited_event_with_design_and_changes() {
    let (p, d) = (preset(), design());
    let ops = json!([set(TITLE, json!({ "size": 120, "color": "#E60012" }))]);
    let fake = Fake::new(vec![reply(ops)]);
    let (event, result, events) = go(request(&p, &d, "제목 더 크게, 빨간색"), &fake);
    assert_eq!(result, Ok(()));
    assert_eq!((events, fake.calls()), (vec![STARTED], 1));
    assert_eq!(event["type"], "edited");
    assert_eq!(
        event["provider"],
        json!({ "id": "claude", "name": "Claude" })
    );
    assert_eq!(event["skipped"], 0);
    assert_eq!(event["design"]["elements"][2]["size"], 120);
    assert_eq!(event["design"]["elements"][2]["color"], "#E60012");
    let mut want = d.clone();
    if let popeditor_core::ElementKind::Text(t) = &mut want.elements[2].kind {
        (t.size, t.color) = (120, "#E60012".into());
    }
    let changes = serde_json::to_value(summarize_diff(&d, &want)).unwrap();
    assert_eq!(event["changes"], changes);
    assert_eq!(event["changes"].as_array().unwrap().len(), 2);
}

#[test]
fn t7_3_run_failures_give_failed_without_design() {
    let (p, d) = (preset(), design());
    let envelope = || Err(RunCause::Cli(RunErrorKind::BadEnvelope));
    let cli = RunCause::Cli(RunErrorKind::Cli { detail: None });
    let cases = [
        (
            vec![Err(RunCause::Missing)],
            Cause::CliMissing,
            "E_CLI_MISSING",
        ),
        (
            vec![Err(RunCause::Cli(RunErrorKind::Login))],
            Cause::Login,
            "E_LOGIN",
        ),
        (
            vec![Err(RunCause::Cli(RunErrorKind::Limit))],
            Cause::Limit,
            "E_LIMIT",
        ),
        (
            vec![envelope(), envelope()],
            Cause::BadResponse,
            "E_BAD_RESPONSE",
        ),
        (vec![Err(RunCause::Timeout)], Cause::Timeout, "E_TIMEOUT"),
        (
            vec![Err(RunCause::Cli(RunErrorKind::Key))],
            Cause::Key,
            "E_KEY",
        ),
        (vec![Err(RunCause::KeyRead)], Cause::KeyRead, "E_KEY_READ"),
        (vec![Err(cli)], Cause::Cli, "E_CLI"),
        (
            vec![Err(RunCause::Cancelled)],
            Cause::Cancelled,
            "E_CANCELLED",
        ),
    ];
    for (replies, cause, code) in cases {
        let calls = replies.len();
        let fake = Fake::new(replies);
        let (event, result, _) = go(request(&p, &d, "배경 밝게"), &fake);
        assert!(
            matches!(&result, Err(Failure::Failed("claude", c, _)) if *c == cause),
            "{code} {result:?}"
        );
        assert_eq!(fake.calls(), calls, "{code}");
        assert!(event.get("design").is_none(), "{code} {event}");
        match cause {
            Cause::Cancelled => assert_eq!(event, json!({ "type": "cancelled" })),
            _ => assert_eq!(
                (&event["type"], &event["error"]["code"]),
                (&json!("failed"), &json!(code))
            ),
        }
    }
}

#[test]
fn t7_4_missing_element_is_skipped_and_carried_in_the_event() {
    let (p, d) = (preset(), design());
    let ops = json!([
        set("ffffffff", json!({ "size": 50 })),
        set(TITLE, json!({ "size": 100 }))
    ]);
    let fake = Fake::new(vec![reply(ops)]);
    let (event, result, _) = go(request(&p, &d, "제목 크게"), &fake);
    assert_eq!(result, Ok(()));
    assert_eq!(event["type"], "edited");
    assert_eq!(event["skipped"], 1);
    assert_eq!(event["design"]["elements"][2]["size"], 100);
}

#[test]
fn two_bad_formats_are_bad_response_and_ask_once_more() {
    let (p, d) = (preset(), design());
    let fake = Fake::new(vec![Ok("잡음".into()), Ok("{\"ops\": 3}".into())]);
    let (event, result, events) = go(request(&p, &d, "제목 크게"), &fake);
    let error = AppError::new(ErrorCode::BadResponse, &[("provider", "Claude")]);
    assert_eq!(
        result,
        Err(Failure::Failed("claude", Cause::BadResponse, error))
    );
    assert_eq!(
        (events, fake.calls()),
        (vec![STARTED, Progress::Retrying], 2)
    );
    assert_eq!(event["error"]["code"], "E_BAD_RESPONSE");
    assert_eq!(event["retryOther"]["id"], "codex");
}

#[test]
fn result_failing_validation_is_refused_without_retry() {
    let p = preset();
    let mut d = design();
    d.canvas.w = 1000;
    let fake = Fake::new(vec![reply(json!([]))]);
    let (event, result, _) = go(request(&p, &d, "제목 크게"), &fake);
    let params = [("field", "design"), ("example", "Design")];
    let error = AppError::new(ErrorCode::Format, &params);
    assert_eq!(result, Err(Failure::Refused(error)));
    assert_eq!(fake.calls(), 1);
    assert_eq!(event["error"]["code"], "E_FORMAT");
    assert_eq!(
        (&event["retryOther"], &event["retryKey"]),
        (&Value::Null, &json!(false))
    );
}

/// 결과 요소 0 개는 생성의 "남은 시안 없음"과 같은 형식 오류 → 1회 재요청 뒤 E_BAD_RESPONSE.
#[test]
fn removing_every_element_is_rejected_as_bad_response() {
    let (p, d) = (preset(), design());
    let all = json!(d.elements.iter().map(|e| remove(&e.id)).collect::<Vec<_>>());
    let fake = Fake::new(vec![reply(all.clone()), reply(all)]);
    let (event, result, _) = go(request(&p, &d, "다 지워"), &fake);
    let error = AppError::new(ErrorCode::BadResponse, &[("provider", "Claude")]);
    assert_eq!(
        result,
        Err(Failure::Failed("claude", Cause::BadResponse, error))
    );
    assert_eq!(fake.calls(), 2);
    assert!(event.get("design").is_none());
}

#[test]
fn t7_7_request_has_image_note_text_and_no_files_paths_or_keys() {
    let (p, d) = (preset(), design());
    let fake = Fake::new(vec![reply(json!([]))]);
    let (_, result, _) = go(request(&p, &d, "제목\u{061C}을 크게"), &fake);
    assert_eq!(result, Ok(()));
    let seen = fake.seen.borrow();
    let (stdin, attachments, schema) = &seen[0];
    assert!(stdin.contains("빨간 운동화 정면, 흰 배경"), "{stdin}");
    assert!(stdin.contains("\"제목을 크게\""), "U+061C 는 빠진다");
    assert_eq!(*attachments, 0);
    for bad in [KEY, ".png", "popasset", "\"src\""] {
        assert!(!stdin.contains(bad), "{bad}");
    }
    assert!(!schema.contains('\n'));
    let parse = |s: &str| serde_json::from_str::<Value>(s).unwrap();
    assert_eq!(parse(schema), parse(edit_prompt::SCHEMA));
}

/// 종단 줄은 자식 프로세스에서 모은다(생성 테스트가 이 바이너리의 로거를 이미 쓴다).
#[test]
fn terminal_log_line_has_counts_and_no_user_text_or_reply() {
    let out = std::process::Command::new(std::env::current_exe().expect("test exe"))
        .args([
            "--ignored",
            "--nocapture",
            "--exact",
            "jobs::edit::tests::log_child",
        ])
        .env(LOG_CHILD, "1")
        .output()
        .expect("run test exe");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
    let lines: Vec<_> = text.lines().filter(|l| l.starts_with("log:")).collect();
    let ok: Vec<_> = lines.iter().filter(|l| l.contains("class=ok")).collect();
    assert_eq!(ok.len(), 1, "{lines:?}");
    let head = "log:INFO jobs: edit provider=claude attempt=1 class=ok ms=";
    assert!(ok[0].starts_with(head), "{}", ok[0]);
    let tail = " ops=1/2 skipped=1 dropped=0 clamped=0 recolored=0 truncated=0";
    assert!(ok[0].ends_with(tail), "{}", ok[0]);
    for secret in ["비밀 문장", "응답 원문"] {
        assert!(!text.contains(secret), "{secret} {text}");
    }
}

#[test]
#[ignore = "terminal_log_line_has_counts_and_no_user_text_or_reply 가 자식 프로세스로 실행한다"]
fn log_child() {
    if std::env::var(LOG_CHILD).is_err() {
        return;
    }
    struct StdoutLog;
    impl log::Log for StdoutLog {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, r: &log::Record) {
            println!("\nlog:{} {}: {}", r.level(), r.target(), r.args());
        }
        fn flush(&self) {}
    }
    log::set_logger(&StdoutLog).expect("only logger in the child");
    log::set_max_level(log::LevelFilter::Debug);
    let (p, d) = (preset(), design());
    let ops = json!([
        set("ffffffff", json!({})),
        set(TITLE, json!({ "text": "응답 원문" }))
    ]);
    let fake = Fake::new(vec![reply(ops)]);
    assert_eq!(go(request(&p, &d, "비밀 문장"), &fake).1, Ok(()));
}
