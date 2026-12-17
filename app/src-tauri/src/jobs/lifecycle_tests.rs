// 작업 수명 공용 경로 테스트(lifecycle.rs 의 `mod tests`): spawn_job + finish 를 클로저 대역으로(정상·준비 실패·
// 준비 중 취소·패닉). 채널은 Rust 쪽 Channel::new 로 받는다. 키링·데이터 폴더·CLI 는 쓰지 않는다.
use super::*;
use serde_json::{json, Value};
use std::sync::mpsc;
use std::time::Duration;
use tauri::ipc::InvokeResponseBody;

/// 이벤트를 JSON 으로 받는 채널.
fn channel() -> (Channel<JobEvent>, mpsc::Receiver<Value>) {
    let (tx, rx) = mpsc::channel();
    let channel = Channel::new(move |body| {
        let InvokeResponseBody::Json(text) = body else {
            panic!("json body");
        };
        tx.send(serde_json::from_str(&text).unwrap()).unwrap();
        Ok(())
    });
    (channel, rx)
}

/// 마지막 이벤트(retrying 이 아닌 것)까지 모은다.
fn collect(rx: &mpsc::Receiver<Value>) -> Vec<Value> {
    let mut events: Vec<Value> = Vec::new();
    while events.last().is_none_or(|e| e["type"] == "retrying") {
        events.push(rx.recv_timeout(Duration::from_secs(5)).expect("event"));
    }
    events
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|e| e["type"].as_str().unwrap()).collect()
}

/// 자리를 잡고 `ready` 로 끝나는 작업을 spawn_job 으로 돌린다. `cancel` 이면 돌리기 전에 취소한다.
fn go(ready: Result<(), AppError>, cancel: bool) -> (JobStore, Vec<Value>) {
    let store = JobStore::new();
    let slot = Slot::take(&store, "edit").expect("slot");
    assert_eq!(slot.id, format!("{:016x}", slot.seed));
    if cancel {
        assert!(store.cancel(&slot.id));
    }
    let (ch, rx) = channel();
    let id = slot.id.clone();
    spawn_job(store.clone(), id, "edit", ch, move |store, emit| {
        let work = |(), emit: &mut dyn FnMut(JobEvent)| {
            emit(JobEvent::Retrying {
                reason: "badResponse",
            });
            failed(AppError::new(ErrorCode::Limit, &[("provider", "Claude")]))
        };
        finish(store, &slot.id, &slot.cancel, "edit", ready, work, emit);
    });
    (store, collect(&rx))
}

/// 정상: 진행 이벤트는 바로, work 의 결과가 마지막 이벤트. 받았을 때 자리는 이미 비었다.
#[test]
fn spawn_job_sends_progress_then_work_result_and_frees_slot() {
    let (store, events) = go(Ok(()), false);
    assert_eq!(kinds(&events), ["retrying", "failed"], "{events:?}");
    let error = AppError::new(ErrorCode::Limit, &[("provider", "Claude")]);
    assert_eq!(events[1]["error"], json!(error));
    assert!(Slot::take(&store, "edit").is_ok(), "slot freed");
}

/// 준비 실패: 취소가 없으면 그 오류로 failed 하나, 준비 중 취소가 들어왔으면 cancelled 하나. 둘 다 work 는 안 돈다.
#[test]
fn spawn_job_ready_failure_is_failed_or_cancelled() {
    let unread = || AppError::new(ErrorCode::Required, &[("field", "preset")]);
    let (store, events) = go(Err(unread()), false);
    assert_eq!(kinds(&events), ["failed"], "{events:?}");
    assert_eq!(events[0]["error"], json!(unread()));
    assert!(Slot::take(&store, "edit").is_ok(), "slot freed");
    let (store, events) = go(Err(unread()), true);
    assert_eq!(kinds(&events), ["cancelled"], "{events:?}");
    assert!(Slot::take(&store, "edit").is_ok(), "slot freed");
}

/// F22(T6.4 대체): 상태판·재시도 대상은 고정 순서 claude → codex → agy(구독 순서는 저장하지 않음).
/// 없는 데이터 폴더를 읽어 기본 설정을 얻는다(파일을 만들지 않음).
#[test]
fn retry_other_uses_fixed_order() {
    let missing = std::env::temp_dir().join(format!("popeditor-jobs-order-{}", std::process::id()));
    let prefs = SettingsStore::load(&missing).get();
    let rows = ["claude", "codex", "agy"].map(|id| StatusRow {
        id,
        installed: true,
        login: ai::Login::LoggedIn,
        plan: ai::Plan::Paid,
        image_input: true,
    });
    let board = board_of(&prefs, &rows, &BTreeMap::new());
    let subs: Vec<_> = board.subs.iter().map(|e| e.0).collect();
    assert_eq!(subs, ["claude", "codex", "agy"]);
    let p = Providers { board: &board };
    assert_eq!(p.retry_other("codex"), Some("claude"));
    assert_eq!(p.retry_other("claude"), Some("codex"));
}

/// 작업 스레드 패닉: 앞서 보낸 진행 이벤트 뒤에 E_IPC failed(cmd = jobs_<종류>), 자리는 빈다.
#[test]
fn spawn_job_panic_sends_ipc_failed_and_frees_slot() {
    let store = JobStore::new();
    let slot = Slot::take(&store, "edit").expect("slot");
    let (ch, rx) = channel();
    spawn_job(store.clone(), slot.id, "edit", ch, |_, emit| {
        emit(JobEvent::Retrying {
            reason: "badResponse",
        });
        panic!("work panicked");
    });
    let events = collect(&rx);
    assert_eq!(kinds(&events), ["retrying", "failed"], "{events:?}");
    let error = AppError::new(ErrorCode::Ipc, &[("cmd", "jobs_edit")]);
    let want = json!({ "type": "failed", "error": error, "retryOther": null });
    assert_eq!(events[1], want);
    assert!(Slot::take(&store, "edit").is_ok(), "slot freed");
}
