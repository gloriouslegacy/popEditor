// jobs real_cli_edit_bench: F7 완료 기준 30초 측정(real_cli_bench 와 같은 방식). 실제 claude CLI·계정 한도를 쓰므로 `#[ignore]` +
// `POPEDITOR_REAL_CLI=claude` 일 때만 돈다. Tauri 없이 edit 흐름 그대로(edit_prompt → ai::run → parse_ops → apply_ops),
// 데이터 폴더·키링·상태 확인 없음(계정 로그인만). CLI 실행은 재요청 포함 MAX_RUNS 회까지(사용자 승인 2026-12-10).
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{atomic::AtomicBool, Arc};
use std::time::Instant;

use popeditor_core::{validate_design, Design, Preset};
use serde_json::json;

use super::edit::{edit, EditRequest};
use super::generate::Failure;
use super::select::Providers;
use super::Cause;
use crate::ai::keys::KeyState;
use crate::ai::model::{Effort, ModelChoice};
use crate::ai::run::{self as ai_run, RunError, RunInput};
use crate::ai::{AuthKind, Login, Plan, StatusRow};

const BASIC: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const MESSAGE: &str = "제목을 더 크게 하고 가격을 빨간색으로";
const ROUNDS: u64 = 5;
const MAX_RUNS: usize = 7;

/// 1080×1920, 로고·필수 문구 없음(edit_tests 와 같은 프리셋).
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

#[test]
#[ignore = "실제 claude CLI 와 계정 한도를 쓴다: POPEDITOR_REAL_CLI=claude"]
fn real_cli_edit_bench() {
    if std::env::var("POPEDITOR_REAL_CLI").as_deref() != Ok("claude") {
        return;
    }
    let preset = preset();
    let design: Design = serde_json::from_str(BASIC).unwrap();
    assert_eq!(validate_design(&design, &preset), vec![]);
    assert!(design.elements.len() >= 3);
    // 상태 확인(CLI 실행)을 아끼려고 claude 행을 로그인됨으로 둔다. 로그인 안 됐으면 실행이 E_LOGIN 으로 끝난다.
    let rows = [StatusRow {
        id: "claude",
        installed: true,
        login: Login::LoggedIn,
        plan: Plan::Paid,
        image_input: true,
    }];
    let order = ["claude".to_owned()];
    let auth = [("claude".to_owned(), AuthKind::Account)].into();
    let keys = [("claude".to_owned(), KeyState::Missing)].into();
    let providers = Providers {
        rows: &rows,
        order: &order,
        auth: &auth,
        keys: &keys,
    };
    // 실행 예산: 넘으면 CLI 를 띄우지 않고 취소로 끝낸다.
    let runs = Cell::new(0);
    let budgeted = |input: &RunInput| {
        if runs.get() >= MAX_RUNS {
            return Err(RunError {
                provider: "Claude",
                cause: ai_run::Cause::Cancelled,
                why: Some("bench run budget".to_owned()),
            });
        }
        runs.set(runs.get() + 1);
        ai_run::run(input)
    };
    let mut secs = Vec::new();
    for round in 1..=ROUNDS {
        let request = EditRequest {
            preset: &preset,
            design: &design,
            selected: None,
            message: MESSAGE,
            provider: "claude",
            auth_override: None,
            choices: BTreeMap::new(),
            choice: Some(ModelChoice {
                model: None,
                effort: Some(Effort::Low),
            }),
            seed: round << 32,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let start = Instant::now();
        let result = edit(request, &providers, &budgeted, &mut |_| {});
        let s = start.elapsed().as_secs_f64();
        secs.push(s);
        let (changes, skipped, class, stop) = match &result {
            Ok(e) => (e.changes.len(), e.skipped, "ok".to_owned(), false),
            Err(Failure::Refused(e)) => (0, 0, e.to_string(), true),
            Err(Failure::Failed(_, cause, e)) => {
                let stop = matches!(cause, Cause::Timeout | Cause::Limit | Cause::Cancelled);
                (0, 0, e.to_string(), stop)
            }
        };
        let class = class.split(':').next().unwrap_or_default();
        let n = runs.get();
        println!("edit round={round} secs={s:.1} class={class} changes={changes} skipped={skipped} cli_runs={n}");
        // 시간 초과·한도 소진·예산 소진·실행 전 거부면 더 돌리지 않는다(계정 한도 보호).
        if stop {
            break;
        }
    }
    secs.sort_by(f64::total_cmp);
    let n = secs.len();
    let median = (secs[(n - 1) / 2] + secs[n / 2]) / 2.0;
    let total = runs.get();
    println!("edit median_secs={median:.1} rounds={n} cli_runs={total}");
    assert!(median <= 30.0, "F7 median {median:.1}s > 30s");
}
