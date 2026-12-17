// jobs_edit 명령 테스트(commands_tests.rs 의 `mod edit`): 경계 검사(T7.8·F7 무결성)·가짜 CLI 이벤트 순서·사용 불가·
// 취소(T7.6)·생성과 같은 자리(E_TOO_MANY). 키링·데이터 폴더·실제 CLI 는 쓰지 않는다.
use super::super::super::lifecycle::ProviderInputs;
use super::*;
use crate::ai::SubState;
use serde_json::value::{to_raw_value, RawValue};

const NOTE: &str = include_str!("../../../shared/fixtures/design/v1/image-note.json");
const TITLE: &str = "a1b2c3d4";

/// 이미지(설명 있음)·로고·제목 3개 시안, 제목 선택, claude 지정.
fn edit_request() -> EditJobRequest {
    EditJobRequest {
        project_id: "abcdef0123456789".to_owned(),
        preset: to_raw_value(&preset()).unwrap(),
        design: RawValue::from_string(NOTE.to_owned()).unwrap(),
        message: "  제목을 더 크게  ".to_owned(),
        selected: Some(TITLE.to_owned()),
        provider: "claude".to_owned(),
        choice: None,
        skills: Vec::new(),
    }
}

fn provider_inputs() -> ProviderInputs {
    let Inputs { board, choices, .. } = inputs();
    ProviderInputs { board, choices }
}

fn ready() -> Result<(ProviderInputs, Vec<crate::skills::Picked>), AppError> {
    Ok((provider_inputs(), Vec::new()))
}

/// 수정 작업 한 번을 끝까지 돌리고 이벤트를 JSON 으로 모은다.
fn go_edit(store: &JobStore, req: &EditJobRequest, p: ProviderInputs, run: &dyn Run) -> Vec<Value> {
    let job = accept_edit(store, req).expect("accepted");
    let mut events = Vec::new();
    run_edit(store, job, req, Ok((p, Vec::new())), run, &mut |e| {
        events.push(serde_json::to_value(e).unwrap())
    });
    events
}

/// 제목 글을 바꾸는 ops 한 개.
fn ops() -> Value {
    let set = json!({ "op": "set", "id": TITLE, "props": { "text": "봄 세일" },
        "element": null, "above": null });
    json!({ "ops": [set] })
}

/// T7.8·F7 무결성: 문장 0(공백만)·1001 → E_REQUIRED·E_RANGE, 1·1000(코드포인트) 통과. 없는 선택 id·깨진 시안·auto·
/// 형식 밖 제공자 → E_FORMAT, 생성 중이면 E_TOO_MANY. 거부는 자리를 잡지 않는다(작업·CLI 없음).
#[test]
fn t7_8_edit_boundary_checks_message_selected_design_provider_and_slot() {
    use ErrorCode as E;
    let with = |f: &dyn Fn(&mut EditJobRequest)| {
        let mut r = edit_request();
        f(&mut r);
        r
    };
    let format =
        |field, example| AppError::new(E::Format, &[("field", field), ("example", example)]);
    let range = [("field", "message"), ("min", "1"), ("max", "1000")];
    let required = AppError::new(E::Required, &[("field", "message")]);
    let mut wide: Value = serde_json::from_str(NOTE).unwrap();
    wide["canvas"]["w"] = json!(1000);
    let rows = [
        (with(&|r| r.message = " \n\t ".into()), required),
        (
            with(&|r| r.message = "가".repeat(1001)),
            AppError::new(E::Range, &range),
        ),
        (
            with(&|r| r.selected = Some("ffffffff".into())),
            format("selected", "a1b2c3d4"),
        ),
        (
            with(&|r| r.design = to_raw_value(&wide).unwrap()),
            format("L_FIELD_DESIGN", "Design"),
        ),
        (
            with(&|r| r.provider = "chatgpt".into()),
            format("provider", "claude"),
        ),
        (
            with(&|r| r.provider = "c".repeat(300)),
            format("provider", "claude"),
        ),
    ];
    let store = JobStore::new();
    for (req, want) in rows {
        assert_eq!(accept_edit(&store, &req).map(|j| j.slot.id), Err(want));
    }
    for message in ["가".to_owned(), "😀".repeat(1000)] {
        let job = accept_edit(&store, &with(&|r| r.message = format!(" {message}\n")));
        let job = job.expect("accepted, slot still free");
        assert_eq!(job.message, message);
        store.end(&job.slot.id);
    }
    let generating = accept(&store, &request(), &no_tmp).expect("generate running");
    let busy = AppError::new(E::TooMany, &[("field", "job"), ("n", "1")]);
    assert_eq!(
        accept_edit(&store, &edit_request()).map(|j| j.slot.id),
        Err(busy)
    );
    store.end(&generating.id);
}

/// 보안 검토: projectId 는 프로젝트 id 형식(소문자 16 hex)만, 밖이면 E_FORMAT·자리 없음.
#[test]
fn edit_rejects_project_id_outside_format() {
    let store = JobStore::new();
    let want = AppError::new(
        ErrorCode::Format,
        &[("field", "projectId"), ("example", "0123456789abcdef")],
    );
    for id in [
        "",
        "abc",
        "ABCDEF0123456789",
        "abcdef012345678g",
        "abcdef01234567890",
    ] {
        let mut req = edit_request();
        req.project_id = id.to_owned();
        let got = accept_edit(&store, &req).map(|j| j.slot.id);
        assert_eq!(got, Err(want.clone()), "{id:?}");
    }
    assert!(
        accept_edit(&store, &edit_request()).is_ok(),
        "no slot taken"
    );
}

/// 보안 검토: 시안·프리셋 JSON 이 상한+1 바이트면 파싱 전에 E_RANGE·자리 없음, 정확히 상한이면 통과. 모양이 틀리면 E_FORMAT.
#[test]
fn edit_rejects_oversized_json_before_parsing() {
    // 객체 안 공백으로 길이를 맞춘다(끝 공백은 RawValue 가 잘라낸다).
    let padded = |json: &str, len: usize| {
        let body = format!("{{{}{}", " ".repeat(len - json.len()), &json[1..]);
        RawValue::from_string(body).unwrap()
    };
    let (note, preset_json) = (NOTE.trim(), serde_json::to_string(&preset()).unwrap());
    let max = popeditor_core::limits::get().design_file_max_bytes;
    let range = |field| {
        let max = max.to_string();
        AppError::new(
            ErrorCode::Range,
            &[("field", field), ("min", "1"), ("max", &max)],
        )
    };
    let store = JobStore::new();
    let mut req = edit_request();
    req.design = padded(note, max + 1);
    assert_eq!(req.design.get().len(), max + 1);
    assert_eq!(
        accept_edit(&store, &req).map(|j| j.slot.id),
        Err(range("L_FIELD_DESIGN"))
    );
    let mut req = edit_request();
    req.preset = padded(&preset_json, max + 1);
    assert_eq!(
        accept_edit(&store, &req).map(|j| j.slot.id),
        Err(range("preset"))
    );
    let mut req = edit_request();
    req.design = RawValue::from_string(r#"{"v":1}"#.to_owned()).unwrap();
    let format = AppError::new(
        ErrorCode::Format,
        &[("field", "L_FIELD_DESIGN"), ("example", "Design")],
    );
    assert_eq!(accept_edit(&store, &req).map(|j| j.slot.id), Err(format));
    let mut req = edit_request();
    req.design = padded(note, max);
    let job = accept_edit(&store, &req).expect("exactly max accepted, no slot taken before");
    store.end(&job.slot.id);
}

/// 가짜 CLI(실제 ai::run 경로): 형식 오류 → 재요청 → started → retrying → edited. 문장은 trim 되어 stdin 에만(argv 없음).
#[test]
fn t7_edit_events_are_started_retrying_edited_in_order() {
    let reply = fake_dir("edit-order").join("reply.json");
    let action = format!("cat '{}'", reply.display());
    let Some(dir) = write("edit-order", "claude", &action) else {
        return;
    };
    let calls = Cell::new(0);
    let run = |input: &RunInput| {
        calls.set(calls.get() + 1);
        let body = match calls.get() {
            1 => json!({ "result": "not json" }),
            _ => json!({ "structured_output": ops() }),
        };
        std::fs::write(&reply, body.to_string()).unwrap();
        run_in(&dir, input)
    };
    let (store, req) = (JobStore::new(), edit_request());
    let events = go_edit(&store, &req, provider_inputs(), &run);
    let read = |f| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let (stdin, argv) = (read("stdin.log"), read("argv.log"));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    let kinds = kinds(&events);
    assert_eq!(kinds, ["started", "retrying", "edited"], "{events:?}");
    let edited = &events[2];
    assert_eq!(
        edited["provider"],
        json!({ "id": "claude", "name": "Claude" })
    );
    assert_eq!(edited["skipped"], 0);
    assert!(
        !edited["changes"].as_array().unwrap().is_empty(),
        "{edited}"
    );
    assert!(
        stdin.contains("제목을 더 크게") && !stdin.contains("크게  "),
        "trimmed"
    );
    assert!(!argv.contains("제목을"), "message not in argv");
    assert!(accept_edit(&store, &req).is_ok(), "slot freed after edited");
}

/// F7(F6 표): 고른 제공자가 사용 불가면 CLI 없이 failed E_PROVIDER_UNUSABLE 하나(Run 대역).
#[test]
fn t7_unusable_provider_fails_without_cli() {
    let mut expired = provider_inputs();
    let claude = expired.board.subs.iter_mut().find(|s| s.0 == "claude");
    claude.expect("claude on board").1 = SubState::LoginNeeded;
    let ran = Cell::new(false);
    let run = |_: &RunInput| {
        ran.set(true);
        Ok(ops().to_string())
    };
    let store = JobStore::new();
    let events = go_edit(&store, &edit_request(), expired, &run);
    assert_eq!(kinds(&events), ["failed"], "{events:?}");
    assert_eq!(events[0]["error"]["code"], "E_PROVIDER_UNUSABLE");
    assert!(!ran.get(), "CLI not run");
}

/// T7.9 백엔드: 화면이 넘긴 마지막 사용 연결을 그대로 쓴다(API 키·OpenRouter 포함, 자동 대상 claude 로 바꾸지 않음).
/// 키가 없으면 실행 없이 failed E_PROVIDER_UNUSABLE 하나 — 자동으로 넘어가기·E_NO_PROVIDER 는 화면 몫(수정은 auto 불가).
#[test]
fn t7_9_edit_uses_given_connection_as_is_key_included() {
    use crate::ai::conn::CONNS;
    use crate::ai::keys::KeyState;
    let store = JobStore::new();
    let with = |id: &str| EditJobRequest {
        provider: id.to_owned(),
        ..edit_request()
    };
    for c in &CONNS {
        let job = accept_edit(&store, &with(c.id)).expect(c.id);
        store.end(&job.slot.id);
    }
    let calls = Cell::new(0);
    let run = |_: &RunInput| {
        calls.set(calls.get() + 1);
        Ok(ops().to_string())
    };
    let events = go_edit(&store, &with("anthropic"), provider_inputs(), &run);
    assert_eq!(kinds(&events), ["failed"], "{events:?}");
    let want = json!({ "provider": "L_CONN_ANTHROPIC", "status": "L_AI_STATUS_KEY_MISSING" });
    assert_eq!(events[0]["error"]["params"], want);
    assert_eq!(calls.get(), 0, "not run");
    let mut readable = provider_inputs();
    let key = readable.board.keys.iter_mut().find(|k| k.0 == "anthropic");
    key.expect("anthropic on board").1 = KeyState::Readable;
    let events = go_edit(&store, &with("anthropic"), readable, &run);
    assert_eq!(kinds(&events), ["started", "edited"], "{events:?}");
    let anthropic = json!({ "id": "anthropic", "name": "Anthropic" });
    assert_eq!(events[1]["provider"], anthropic);
    assert_eq!(calls.get(), 1);
}

/// T7.6 백엔드: 수정 중 jobs_cancel → 1초 안 cancelled, CLI·손자 프로세스가 남지 않는다. 수정 중 생성 요청은 E_TOO_MANY.
#[test]
fn t7_6_edit_cancel_kills_tree_and_generate_is_refused_while_editing() {
    let pids = fake_dir("edit-cancel");
    let (child, grandchild) = (pids.join("child.pid"), pids.join("grandchild.pid"));
    let action = format!("echo $$ > '{}'\n{}", child.display(), tree(&grandchild));
    let Some(dir) = write("edit-cancel", "claude", &action) else {
        return;
    };
    let (store, req) = (JobStore::new(), edit_request());
    let job = accept_edit(&store, &req).expect("accepted");
    let id = job.slot.id.clone();
    let (tx, rx) = mpsc::channel();
    let (second, cancelled_at) = std::thread::scope(|s| {
        let worker = s.spawn(|| {
            let run = |input: &RunInput| run_in(&dir, input);
            run_edit(&store, job, &req, ready(), &run, &mut |e| {
                tx.send(serde_json::to_value(e).unwrap()).unwrap()
            });
        });
        let start = Instant::now();
        while read_pid(&grandchild).is_none() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let second = accept(&store, &request(), &no_tmp).map(|j| j.id);
        assert!(store.cancel(&id), "running edit found");
        let cancelled_at = Instant::now();
        worker.join().expect("worker");
        (second, cancelled_at.elapsed())
    });
    let events: Vec<Value> = rx.try_iter().collect();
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

fn pick(provider: &str, model: Option<&str>, effort: Option<&str>) -> Option<ChoiceRequest> {
    Some(ChoiceRequest {
        provider: provider.to_owned(),
        model: model.map(str::to_owned),
        effort: effort.map(str::to_owned),
    })
}

/// F7 입력 줄(2026-12-10): 요청 choice 가 가짜 CLI argv 맨 앞에 붙고(실제 ai::run 경로), 다음 요청(choice 없음)은
/// 설정값(opus·xhigh) 그대로 — 설정은 바뀌지 않는다. 요청 JSON 의 `choice` 는 생성과 같은 모양.
#[test]
fn edit_request_choice_reaches_cli_argv_for_that_request_only() {
    let reply = fake_dir("edit-model").join("reply.json");
    let action = format!("cat '{}'", reply.display());
    let Some(dir) = write("edit-model", "claude", &action) else {
        return;
    };
    let run = |input: &RunInput| {
        let body = json!({ "structured_output": ops() });
        std::fs::write(&reply, body.to_string()).unwrap();
        run_in(&dir, input)
    };
    let settings = || {
        let mut p = provider_inputs();
        let opus = crate::ai::model::validate("claude", Some("claude-opus-5-5"), Some("xhigh"));
        p.choices.insert("claude".to_owned(), opus.unwrap());
        p
    };
    let store = JobStore::new();
    let head = |req: &EditJobRequest| {
        let events = go_edit(&store, req, settings(), &run);
        let argv = std::fs::read_to_string(dir.join("argv.log")).unwrap_or_default();
        let head: Vec<String> = argv.lines().take(5).map(str::to_owned).collect();
        (kinds(&events).join(","), head)
    };
    let mut req = edit_request();
    req.choice = pick("claude", Some("claude-haiku-5-5"), Some("max"));
    let chosen = head(&req);
    let plain = head(&edit_request());
    std::fs::remove_dir_all(&dir).expect("cleanup");
    let want = |m: &str, e: &str| {
        let argv = ["--model", m, "--effort", e, "-p"].map(String::from);
        ("started,edited".to_owned(), argv.to_vec())
    };
    assert_eq!(chosen, want("claude-haiku-5-5", "max"));
    assert_eq!(plain, want("claude-opus-5-5", "xhigh"));
    let body = json!({ "projectId": "abcdef0123456789", "preset": preset(),
        "design": serde_json::from_str::<Value>(NOTE).unwrap(), "message": "x", "provider": "claude",
        "choice": { "provider": "claude", "model": "claude-sonnet-5-5", "effort": "low" } });
    let parsed: EditJobRequest = serde_json::from_str(&body.to_string()).unwrap();
    let job = accept_edit(&store, &parsed).expect("accepted");
    let low = crate::ai::model::validate("claude", Some("claude-sonnet-5-5"), Some("low")).unwrap();
    assert_eq!(job.choice, Some(low));
}

/// F7·F4 규칙: 목록 밖 모델·지원 안 하는 강도·강도 지원 제공자의 빈 강도·provider 와 다른 choice.provider → E_FORMAT,
/// 자리를 잡지 않는다(작업·CLI 없음 — 거부 뒤 같은 저장소에서 바로 받아들여짐).
#[test]
fn edit_choice_outside_catalog_or_other_provider_is_format_error_without_slot() {
    let format = |field, example| {
        AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
    };
    let sonnet = Some("claude-sonnet-5-5");
    let rows = [
        (
            pick("claude", Some("gpt-9"), Some("low")),
            format("model", "L_AI_MODEL_DEFAULT"),
        ),
        (
            pick("claude", sonnet, Some("ultra")),
            format("effort", "low"),
        ),
        (pick("claude", sonnet, None), format("effort", "low")),
        (
            pick("claude", None, Some("high")),
            format("model", "claude-sonnet-5-5"),
        ),
        (pick("codex", None, None), format("provider", "claude")),
        (pick("nope", None, None), format("provider", "claude")),
    ];
    let store = JobStore::new();
    for (choice, want) in rows {
        let mut req = edit_request();
        req.choice = choice;
        assert_eq!(accept_edit(&store, &req).map(|j| j.slot.id), Err(want));
    }
    let mut req = edit_request();
    req.provider = "agy".to_owned();
    req.choice = pick("agy", None, Some("high"));
    let got = accept_edit(&store, &req).map(|j| j.slot.id);
    assert_eq!(got, Err(format("effort", "null")));
    req.choice = pick("agy", None, None);
    let job = accept_edit(&store, &req).expect("agy default accepted, no slot taken before");
    let default = crate::ai::model::normalize("agy", None, None);
    assert_eq!(job.choice, Some(default));
    let raw = ["low", "medium", "high"].map(|e| format!("gemini-4-carbon-{e}"));
    crate::ai::fetched::put("agy", raw.to_vec()).expect("carbon list");
    req.choice = pick("agy", Some("gemini-4-carbon"), Some("xhigh"));
    let got = accept_edit(&store, &req).map(|j| j.slot.id);
    assert_eq!(got, Err(format("effort", "low")), "T18.6");
}

/// F13(T13.3·T13.6): 401 로 쉬던 사용량 자동 조회는 그 연결로 생성·수정이 성공하면 풀리고(다음 조회가 바로 돈다),
/// 다른 연결로 성공하면 그대로 쉰다. 명령과 같게 이벤트마다 `resume_usage` 를 부른다. 생성·수정 모두 claude 로 돈다.
#[test]
fn t13_success_on_the_rested_connection_resumes_its_usage_fetch() {
    use crate::ai::usage::{Failure, UsageCache};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let generate = |emit: &mut dyn FnMut(JobEvent)| {
        let (store, req) = (JobStore::new(), request());
        let job = accept(&store, &req, &no_tmp).expect("accepted");
        let run = |input: &RunInput| {
            let wire: Value = serde_json::from_str(&envelope(&input.stdin)).unwrap();
            Ok(wire["structured_output"].to_string())
        };
        run_job(&store, job, &req, Ok(inputs()), &run, emit);
    };
    let edit = |emit: &mut dyn FnMut(JobEvent)| {
        let (store, req) = (JobStore::new(), edit_request());
        let job = accept_edit(&store, &req).expect("accepted");
        let run = |_: &RunInput| Ok(ops().to_string());
        run_edit(&store, job, &req, ready(), &run, emit);
    };
    type Flow<'a> = &'a dyn Fn(&mut dyn FnMut(JobEvent));
    let flows: [(Flow, &str); 2] = [(&generate, "done"), (&edit, "edited")];
    for (flow, end) in flows {
        for (rested, fetches) in [("claude", 2), ("codex", 1)] {
            let calls = Arc::new(AtomicUsize::new(0));
            let counted = Arc::clone(&calls);
            let fetch = move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Err(Failure::Unauthorized)
            };
            let usage = UsageCache::fake_source(rested, fetch, chrono::Utc::now);
            usage.get(rested, false);
            usage.get(rested, false);
            assert_eq!(calls.load(Ordering::SeqCst), 1, "rests after 401");
            let mut kinds = Vec::new();
            flow(&mut |e: JobEvent| {
                e.resume_usage(&usage);
                kinds.push(e.kind());
            });
            assert_eq!(kinds, ["started", end]);
            usage.get(rested, false);
            let got = calls.load(Ordering::SeqCst);
            assert_eq!(got, fetches, "{end} rested={rested}");
        }
    }
}
