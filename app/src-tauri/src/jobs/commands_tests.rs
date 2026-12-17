// jobs 명령 테스트(commands.rs 의 `mod tests`): 가짜 CLI(ai fake_cli, 실제 ai::run 경로)로 이벤트 순서·취소 뒤
// 남은 프로세스·동시 2번째 거부·실패 뒤 다시 받기(T6.2·T6.7 백엔드)와 경계 검사. 키링·데이터 폴더·실제 CLI 는 쓰지 않는다.
use super::super::generate::Run;
use super::super::lifecycle::Inputs;
use super::*;
use crate::ai::fake_cli::{fail, run_in, tree, write};
use crate::ai::run::RunInput;
use crate::ai::StatusRow;
use crate::ai::{self, Login, Plan};
use popeditor_core::{Preset, Template};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;
use std::time::Instant;

const BUILTIN: &str = include_str!("../../resources/templates/builtin.json");
const TEMPLATE: &str = "builtin-sale-portrait";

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

/// claude·codex 둘 다 사용 가능(키링 항목 없음), 우선순위 claude → codex. 템플릿은 직접 고름.
fn inputs() -> Inputs {
    let row = |id| StatusRow {
        id,
        installed: true,
        login: Login::LoggedIn,
        plan: Plan::Paid,
        image_input: true,
    };
    let ids = ["claude", "codex"];
    let all: Vec<Template> = serde_json::from_str(BUILTIN).unwrap();
    Inputs {
        preset: preset(),
        templates: Vec::new(),
        chosen: all.into_iter().find(|t| t.id == TEMPLATE),
        board: ai::board(&ai::Inputs {
            rows: Some(&ids.map(row)),
            keys: &BTreeMap::new(),
            non_sub: &[],
            logging_in: None,
            disabled: &[],
            order: &ids.map(String::from),
        }),
        choices: BTreeMap::new(),
        skills: Vec::new(),
    }
}

fn request() -> GenerateRequest {
    GenerateRequest {
        preset_id: "0123456789abcdef".to_owned(),
        prompt: "  봄 시즌 세일 30%  ".to_owned(),
        attachments: Vec::new(),
        template_id: Some(TEMPLATE.to_owned()),
        count: 1,
        provider: "claude".to_owned(),
        choice: None,
        skills: Vec::new(),
    }
}

/// 첨부 tmp 조회 대역(아무 키도 없음).
fn no_tmp(_: &str) -> Option<Attached> {
    None
}

/// 가짜 CLI 폴더(fake_cli::write 와 같은 이름 규칙). 스크립트가 쓸 파일 경로를 미리 알려고 쓴다.
fn fake_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("popeditor-run-{}-{tag}", std::process::id()))
}

/// stdin 문서의 `<data>` 템플릿 뼈대를 그대로 채운 claude 봉투(시안 수 = 요청 수).
fn envelope(stdin: &str) -> String {
    let (_, rest) = stdin.split_once("<data>\n").unwrap();
    let (body, _) = rest.split_once("\n</data>").unwrap();
    let data: Value = serde_json::from_str(body).unwrap();
    let ids = data["designs"].as_array().unwrap();
    let list: Vec<Value> = ids
        .iter()
        .map(|id| {
            let elements = &data["templates"][id.as_str().unwrap()]["elements"];
            json!({ "template": id, "background": "#FFFFFF", "elements": elements })
        })
        .collect();
    json!({ "structured_output": { "designs": list } }).to_string()
}

/// 작업 한 번을 끝까지 돌리고 이벤트를 JSON 으로 모은다.
fn go(store: &JobStore, run: &dyn Run) -> (String, Vec<Value>) {
    let req = request();
    let job = accept(store, &req, &no_tmp).expect("accepted");
    let id = job.id.clone();
    let mut events = Vec::new();
    let mut emit = |e: JobEvent| events.push(serde_json::to_value(e).unwrap());
    run_job(store, job, &req, Ok(inputs()), run, &mut emit);
    (id, events)
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|e| e["type"].as_str().unwrap()).collect()
}

/// /proc 에 있고 좀비(Z)가 아니면 살아 있다(exec_tests 와 같은 판정, /proc 있는 OS 에서만 뜻이 있음).
fn alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
        !s.rsplit_once(") ")
            .is_some_and(|(_, st)| st.starts_with('Z'))
    })
}

fn read_pid(path: &Path) -> Option<u32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// 형식 오류 → 1회 재요청 → 성공: started → retrying → done. 끝나면 자리가 빈다.
#[test]
fn t6_events_are_started_retrying_done_in_order() {
    let reply = fake_dir("jobs-order").join("reply.json");
    let action = format!("cat '{}'", reply.display());
    let Some(dir) = write("jobs-order", "claude", &action) else {
        return;
    };
    let calls = Cell::new(0);
    let run = |input: &RunInput| {
        calls.set(calls.get() + 1);
        let body = match calls.get() {
            1 => r#"{"result":"not json"}"#.to_owned(),
            _ => envelope(&input.stdin),
        };
        std::fs::write(&reply, body).unwrap();
        run_in(&dir, input)
    };
    let store = JobStore::new();
    let (id, events) = go(&store, &run);
    let stdin = std::fs::read_to_string(dir.join("stdin.log")).unwrap_or_default();
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(
        kinds(&events),
        ["started", "retrying", "done"],
        "{events:?}"
    );
    let want = json!({ "type": "started", "jobId": id,
        "provider": { "id": "claude", "name": "Claude" }, "stepped": false });
    assert_eq!(events[0], want);
    assert_eq!(
        events[1],
        json!({ "type": "retrying", "reason": "badResponse" })
    );
    let done = &events[2];
    assert_eq!(
        (&done["requested"], &done["provider"]["id"]),
        (&json!(1), &json!("claude"))
    );
    assert_eq!(done["preset"]["id"], "0123456789abcdef");
    let designs = done["designs"].as_array().unwrap();
    assert_eq!(designs.len(), 1);
    assert_eq!(designs[0]["templateId"], TEMPLATE);
    assert_eq!(designs[0]["imageAsText"], false);
    assert!(
        stdin.contains("봄 시즌 세일 30%") && !stdin.contains("30%  "),
        "trimmed prompt"
    );
    assert!(
        accept(&store, &request(), &no_tmp).is_ok(),
        "slot freed after done"
    );
}

/// T6.2·동시 1개: 실행 중 2번째 요청은 E_TOO_MANY, 취소하면 1초 안에 cancelled 이고 CLI·손자 프로세스가 남지 않는다.
#[test]
fn t6_2_cancel_kills_tree_and_second_request_is_refused_while_running() {
    let pids = fake_dir("jobs-cancel");
    let (child, grandchild) = (pids.join("child.pid"), pids.join("grandchild.pid"));
    let action = format!("echo $$ > '{}'\n{}", child.display(), tree(&grandchild));
    let Some(dir) = write("jobs-cancel", "claude", &action) else {
        return;
    };
    let store = JobStore::new();
    let req = request();
    let job = accept(&store, &req, &no_tmp).expect("accepted");
    let id = job.id.clone();
    let (tx, rx) = mpsc::channel();
    let (second, cancelled_at, events) = std::thread::scope(|s| {
        let worker = s.spawn(|| {
            let run = |input: &RunInput| run_in(&dir, input);
            let mut emit = |e: JobEvent| tx.send(serde_json::to_value(e).unwrap()).unwrap();
            run_job(&store, job, &req, Ok(inputs()), &run, &mut emit);
        });
        let start = Instant::now();
        while read_pid(&grandchild).is_none() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let second = accept(&store, &request(), &no_tmp).map(|j| j.id);
        assert!(store.cancel(&id), "running job found");
        let cancelled_at = Instant::now();
        worker.join().expect("worker");
        (
            second,
            cancelled_at.elapsed(),
            rx.try_iter().collect::<Vec<_>>(),
        )
    });
    let pids = [read_pid(&child), read_pid(&grandchild)].map(|p| p.expect("pid written"));
    let gone = (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        pids.iter().all(|&p| !alive(p))
    });
    std::fs::remove_dir_all(&dir).expect("cleanup");
    let busy = AppError::new(ErrorCode::TooMany, &[("field", "job"), ("n", "1")]);
    assert_eq!(second, Err(busy));
    assert_eq!(kinds(&events), ["started", "cancelled"], "{events:?}");
    assert!(cancelled_at < Duration::from_secs(1), "{cancelled_at:?}");
    assert!(gone, "processes left {pids:?}");
    assert!(!store.cancel(&id), "slot freed after cancel");
}

/// 상태 읽기가 실패해도 그 전에 취소가 들어왔으면 failed 가 아니라 cancelled 하나, 자리는 빈다.
#[test]
fn gather_failure_after_cancel_emits_cancelled() {
    let store = JobStore::new();
    let req = request();
    let job = accept(&store, &req, &no_tmp).expect("accepted");
    assert!(store.cancel(&job.id));
    let mut events = Vec::new();
    let mut emit = |e: JobEvent| events.push(serde_json::to_value(e).unwrap());
    let unread = AppError::new(ErrorCode::Required, &[("field", "preset")]);
    let run = |_: &RunInput| -> Result<String, crate::ai::run::RunError> { panic!("CLI not run") };
    run_job(&store, job, &req, Err(unread), &run, &mut emit);
    assert_eq!(kinds(&events), ["cancelled"], "{events:?}");
    assert!(accept(&store, &req, &no_tmp).is_ok(), "slot freed");
}

/// 실패 이벤트: 코드·문구·재시도 대상(다른 제공자). T6.7 백엔드: 실패 뒤 같은 요청을 그대로 다시 받는다.
#[test]
fn t6_7_failed_event_has_retry_targets_and_same_request_is_accepted_again() {
    let Some(dir) = write(
        "jobs-limit",
        "claude",
        &fail(1, "Claude AI usage limit reached"),
    ) else {
        return;
    };
    let run = |input: &RunInput| run_in(&dir, input);
    let store = JobStore::new();
    let (_, events) = go(&store, &run);
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(kinds(&events), ["started", "failed"], "{events:?}");
    let error = AppError::new(ErrorCode::Limit, &[("provider", "L_CONN_CLAUDE")]);
    let want = json!({ "type": "failed", "error": error,
        "retryOther": { "id": "codex", "name": "Codex" } });
    assert_eq!(events[1], want);
    assert!(accept(&store, &request(), &no_tmp).is_ok());
}

/// T6.1(HTTP 두 종): 실행 원인 Network·Busy → jobs 원인 Network·AiBusy, E_NETWORK·E_AI_BUSY 실패 이벤트(재시도 버튼 있음).
#[test]
fn t6_1_network_and_busy_give_failed_event() {
    use crate::ai::run::{Cause as RunCause, RunError};
    use crate::jobs::Cause;
    let network = AppError::new(ErrorCode::Network, &[]);
    let busy = AppError::new(ErrorCode::AiBusy, &[("provider", "Claude")]);
    let cases = [
        (RunCause::Network, Cause::Network, network),
        (RunCause::Busy, Cause::AiBusy, busy),
    ];
    for (cause, jobs_cause, error) in cases {
        assert_eq!(Cause::from_run(&cause), Some(jobs_cause));
        let run = |_: &RunInput| {
            Err(RunError {
                provider: "Claude",
                cause: cause.clone(),
                why: None,
            })
        };
        let (_, events) = go(&JobStore::new(), &run);
        assert_eq!(kinds(&events), ["started", "failed"], "{events:?}");
        let want = json!({ "type": "failed", "error": error,
            "retryOther": { "id": "codex", "name": "Codex" } });
        assert_eq!(events[1], want);
    }
}

/// spec F12 예외(HTTP 첨부): 실행 원인 FileSize·ImagePixels·FileBroken → 같은 이름의 jobs 원인,
/// 실패 이벤트 E_FILE_SIZE{file, limit}·E_IMAGE_PIXELS{file, limit}·E_FILE_BROKEN{file}(연결 이름 없음,
/// 원래 파일 이름). 깨진 첨부만 다른 제공자로 재시도를 숨긴다(retryOther null).
#[test]
fn http_attachment_errors_give_failed_event_with_file_name() {
    use crate::ai::run::{Cause as RunCause, RunError};
    use crate::jobs::Cause;
    let file = "여름 포스터.png".to_owned();
    let size = AppError::new(ErrorCode::FileSize, &[("file", &file), ("limit", "10")]);
    let params = [("file", file.as_str()), ("limit", "40000000")];
    let pixels = AppError::new(ErrorCode::ImagePixels, &params);
    let broken = AppError::new(ErrorCode::FileBroken, &[("file", &file)]);
    let codex = json!({ "id": "codex", "name": "Codex" });
    let cases = [
        (
            RunCause::FileSize {
                file: file.clone(),
                limit_mb: 10,
            },
            Cause::FileSize,
            size,
            codex.clone(),
        ),
        (
            RunCause::ImagePixels {
                file: file.clone(),
                max_pixels: 40_000_000,
            },
            Cause::ImagePixels,
            pixels,
            codex,
        ),
        (
            RunCause::FileBroken { file: file.clone() },
            Cause::FileBroken,
            broken,
            Value::Null,
        ),
    ];
    for (cause, jobs_cause, error, retry_other) in cases {
        assert_eq!(Cause::from_run(&cause), Some(jobs_cause));
        let run = |_: &RunInput| {
            Err(RunError {
                provider: "Anthropic",
                cause: cause.clone(),
                why: None,
            })
        };
        let (_, events) = go(&JobStore::new(), &run);
        assert_eq!(kinds(&events), ["started", "failed"], "{events:?}");
        let want = json!({ "type": "failed", "error": error, "retryOther": retry_other });
        assert_eq!(events[1], want);
    }
}

/// T2.9 백엔드: 설정의 모델·강도가 가짜 CLI argv 맨 앞에 붙는다(실제 ai::run 경로). 요청 JSON 의 `choice` 는 선택 칸.
#[test]
fn settings_model_and_effort_reach_cli_argv() {
    let reply = fake_dir("jobs-model").join("reply.json");
    let action = format!("cat '{}'", reply.display());
    let Some(dir) = write("jobs-model", "claude", &action) else {
        return;
    };
    let run = |input: &RunInput| {
        std::fs::write(&reply, envelope(&input.stdin)).unwrap();
        run_in(&dir, input)
    };
    let mut inputs = inputs();
    let opus = crate::ai::model::validate("claude", Some("claude-opus-5-5"), Some("xhigh"));
    inputs.choices.insert("claude".to_owned(), opus.unwrap());
    let (store, req) = (JobStore::new(), request());
    let job = accept(&store, &req, &no_tmp).expect("accepted");
    let mut kinds = Vec::new();
    run_job(&store, job, &req, Ok(inputs), &run, &mut |e| {
        kinds.push(e.kind())
    });
    let argv = std::fs::read_to_string(dir.join("argv.log")).unwrap_or_default();
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(kinds, ["started", "done"]);
    let head: Vec<_> = argv.lines().take(5).collect();
    assert_eq!(
        head,
        ["--model", "claude-opus-5-5", "--effort", "xhigh", "-p"]
    );
    let body = json!({ "presetId": "p", "prompt": "x", "count": 1, "provider": "claude",
        "choice": { "provider": "claude", "model": null, "effort": "low" } });
    let parsed: GenerateRequest = serde_json::from_value(body).unwrap();
    let choice = parsed.choice.expect("choice");
    assert_eq!(
        (&*choice.provider, choice.model, choice.effort.as_deref()),
        ("claude", None, Some("low"))
    );
}

/// T5.3: assets 가 tmp 에 받아 둔 첨부 키는 받아들이고, 원래 이름·크기·tmp 경로·확장자로 첨부를 만든다.
#[test]
fn t5_3_request_with_attachment_in_tmp_is_accepted() {
    let dir = fake_dir("jobs-tmp");
    let tmp = TmpAssets::new(&dir);
    // 헤더만 있는 PNG 40×30(시그니처 + IHDR).
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x28\0\0\0\x1e".to_vec();
    png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    let key = tmp.import_for_test("상품.png", &png).expect("png key");
    let mut req = request();
    req.attachments = vec![key.clone()];
    let store = JobStore::new();
    let got = accept(&store, &req, &|k| from_tmp(&tmp, k)).map(|j| j.attachments);
    let unknown = from_tmp(&tmp, &format!("{}.png", "b".repeat(64))).is_none();
    std::fs::remove_dir_all(&dir).expect("cleanup");
    let attached = got.expect("accepted");
    let a = &attached[0];
    let meta = (a.key.as_str(), a.info.name.as_str(), a.info.w, a.info.h);
    assert_eq!(meta, (key.as_str(), "상품.png", 40, 30));
    assert_eq!(a.ext, ImageExt::Png);
    assert!(a.source.starts_with(&dir) && a.source.ends_with(&key));
    assert!(unknown, "key not imported by this app");
}

#[test]
fn boundary_rejects_prompt_and_attachments_without_taking_slot() {
    use ErrorCode as E;
    let key = format!("{}.png", "a".repeat(64));
    let with = |f: &dyn Fn(&mut GenerateRequest)| {
        let mut r = request();
        f(&mut r);
        r
    };
    let range = [("field", "prompt"), ("min", "1"), ("max", "2000")];
    let format = [("field", "attachments"), ("example", "<sha256>.png")];
    let rows = [
        (
            with(&|r| r.prompt = "   ".into()),
            E::Required,
            &[("field", "prompt")][..],
        ),
        (
            with(&|r| r.prompt = "가".repeat(2001)),
            E::Range,
            &range[..],
        ),
        (
            with(&|r| r.attachments = vec![key.clone(); 11]),
            E::TooMany,
            &[("field", "attachments"), ("n", "10")][..],
        ),
        (
            with(&|r| r.attachments = vec!["../x.png".into()]),
            E::Format,
            &format[..],
        ),
        (
            with(&|r| r.attachments = vec![key.clone()]),
            E::Format,
            &format[..],
        ),
    ];
    let store = JobStore::new();
    for (req, code, params) in rows {
        let got = accept(&store, &req, &no_tmp).map(|j| j.id);
        assert_eq!(got, Err(AppError::new(code, params)));
    }
    let longest = with(&|r| r.prompt = "가".repeat(2000));
    let job = accept(&store, &longest, &no_tmp).expect("2000 chars accepted, slot still free");
    assert_eq!(job.id.len(), 16);
}

/// `jobs_edit` 테스트(위 대역·도우미를 그대로 쓴다).
#[path = "commands_edit_tests.rs"]
mod edit;
