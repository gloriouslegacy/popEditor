// 수정 요청 스킬 배선 시험(commands_edit.rs 의 `mod skills_tests`): T15.5 수정 쪽 — 쓰는 곳 수정인 자동 스킬·칩 →
// 수정 지시문 스킬 구역의 집합·순서, 스킬 0개면 지시문 바이트 불변, 합계 초과·칩 오류는 실행 전 failed 하나,
// 칩 개수·이름 길이 경계 검사. 스킬은 jobs_edit 작업 스레드와 같은 `for_request(…, Place::Edit, …)` 로 읽는다.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::super::edit_prompt::{self, EditPromptInput};
use super::*;
use crate::ai::run::{RunError, RunInput};
use crate::ai::{Login, Plan, StatusRow};
use crate::skills::{for_request, BUILTIN_COUNT};

const NOTE: &str = include_str!("../../../shared/fixtures/design/v1/image-note.json");
const TITLE: &str = "a1b2c3d4";

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-jobs-skills-edit-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    /// 내 스킬 하나(`skills/<이름>/SKILL.md`). 본문 첫 줄 `BODY:<이름>:` 로 지시문 안 위치를 찾는다.
    fn put(&self, name: &str, when: &str, place: &str, enabled: bool, body: &str) {
        let dir = self.0.join("skills").join(name);
        fs::create_dir_all(&dir).expect("skill dir");
        let text = format!(
            "---\nname: {name}\ndescription: d\nmetadata:\n  popeditor-when: \"{when}\"\n  \
             popeditor-where: \"{place}\"\n  popeditor-enabled: \"{enabled}\"\n---\nBODY:{name}:\n{body}\n"
        );
        fs::write(dir.join("SKILL.md"), text).expect("SKILL.md");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

fn preset() -> Value {
    json!({
        "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
        "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
        "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
        "brand": { "logos": [], "colors": ["#E60012"],
            "titleFont": { "family": "Noto Serif KR", "weight": 900 },
            "bodyFont": { "family": "Pretendard", "weight": 400 },
            "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
        "safeMargin": { "top": 40, "bottom": 40, "left": 40, "right": 40 },
        "logoAnchor": "none"
    })
}

/// 화면이 보내는 JSON(제목 선택, claude 지정). `skills` 가 null 이면 칸을 빼고 보낸다(옛 요청).
fn request(skills: Value) -> EditJobRequest {
    let design: Value = serde_json::from_str(NOTE).unwrap();
    let mut body = json!({ "projectId": "abcdef0123456789", "preset": preset(), "design": design,
        "message": "제목을 더 크게", "selected": TITLE, "provider": "claude" });
    if !skills.is_null() {
        body["skills"] = skills;
    }
    serde_json::from_str(&body.to_string()).unwrap()
}

/// claude 사용 가능(키링 항목 없음).
fn provider_inputs() -> ProviderInputs {
    let row = StatusRow {
        id: "claude",
        installed: true,
        login: Login::LoggedIn,
        plan: Plan::Paid,
        image_input: true,
    };
    ProviderInputs {
        board: ai::board(&ai::Inputs {
            rows: Some(&[row]),
            keys: &BTreeMap::new(),
            non_sub: &[],
            logging_in: None,
            disabled: &[],
            order: &["claude".to_owned()],
        }),
        choices: BTreeMap::new(),
    }
}

/// 제목 글을 바꾸는 ops 한 개.
fn ops() -> String {
    let set = json!({ "op": "set", "id": TITLE, "props": { "text": "봄 세일" },
        "element": null, "above": null });
    json!({ "ops": [set] }).to_string()
}

/// 한 번 돌린 결과: 이벤트(JSON)·실행마다 받은 stdin·작업 시드.
struct Ran {
    events: Vec<Value>,
    stdins: Vec<String>,
    seed: u64,
}

/// accept_edit → 스킬 고르기(jobs_edit 작업 스레드와 같은 호출) → run_edit.
fn go(dir: &TempDir, skills: Value) -> Ran {
    let req = request(skills);
    let store = JobStore::new();
    let job = accept_edit(&store, &req).expect("accepted");
    let seed = job.slot.seed;
    let (skill_store, settings) = (SkillStore::new(&dir.0), SettingsStore::load(&dir.0));
    let picked = for_request(&skill_store, &settings, Place::Edit, &req.skills);
    let seen = RefCell::new(Vec::new());
    let run = |input: &RunInput| -> Result<String, RunError> {
        seen.borrow_mut().push(input.stdin.clone());
        Ok(ops())
    };
    let mut events = Vec::new();
    let mut emit = |e: JobEvent| events.push(serde_json::to_value(e).unwrap());
    let inputs = picked.map(|s| (provider_inputs(), s));
    run_edit(&store, job, &req, inputs, &run, &mut emit);
    assert!(accept_edit(&store, &req).is_ok(), "slot freed");
    let stdins = seen.into_inner();
    Ran {
        events,
        stdins,
        seed,
    }
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|e| e["type"].as_str().unwrap()).collect()
}

/// 스킬 구역의 스킬 순서(내 스킬 이름).
fn blocks(stdin: &str) -> Vec<&str> {
    let names = stdin.split("<skill-").skip(1).filter_map(|block| {
        let (_, rest) = block.split_once("BODY:")?;
        Some(rest.split_once(':')?.0)
    });
    names.collect()
}

/// 자동(켜짐·쓰는 곳 수정 포함, 목록 순) → 칩만으로 고른 것(고른 순), 대소문자 다른 칩은 한 번만.
/// 생성 전용·꺼짐·부를 때만(칩 없음)은 빠진다(T15.5 수정 쪽).
#[test]
fn t15_5_edit_puts_edit_auto_then_chips_in_order_once_each() {
    let dir = TempDir::new("order");
    dir.put("brand-tone", "auto", "generate", true, "generate only");
    dir.put("c-auto-both", "auto", "generate,edit", true, "both");
    dir.put("a-edit-auto", "auto", "edit", true, "edit");
    dir.put("b-off", "auto", "edit", false, "off");
    dir.put("z-manual", "manual", "generate,edit", true, "z");
    dir.put("m-manual", "manual", "edit", true, "m");
    dir.put("n-unpicked", "manual", "edit", true, "n");
    let chips = json!(["z-manual", "A-EDIT-AUTO", "m-manual", "z-manual"]);
    let ran = go(&dir, chips);
    assert_eq!(
        kinds(&ran.events),
        ["started", "edited"],
        "{:?}",
        ran.events
    );
    let want = ["a-edit-auto", "c-auto-both", "z-manual", "m-manual"];
    assert_eq!(blocks(&ran.stdins[0]), want);
    assert!(ran.stdins[0].contains("[참고 스킬]"));
}

/// 넣을 스킬이 없으면(옛 요청·생성 전용 자동 스킬만 있음) 수정 지시문은 스킬 없는 문서와 바이트 단위로 같다(T15.6).
#[test]
fn t15_5_edit_without_skills_keeps_prompt_bytes() {
    let dir = TempDir::new("none");
    dir.put("brand-tone", "auto", "generate", true, "generate only");
    for skills in [Value::Null, json!([])] {
        let ran = go(&dir, skills);
        assert_eq!(
            kinds(&ran.events),
            ["started", "edited"],
            "{:?}",
            ran.events
        );
        let req = request(Value::Null);
        let preset: Preset = serde_json::from_str(req.preset.get()).unwrap();
        let design: Design = serde_json::from_str(req.design.get()).unwrap();
        let want = edit_prompt::build(&EditPromptInput {
            preset: &preset,
            design: &design,
            selected: Some(TITLE),
            message: "제목을 더 크게",
            skills: &[],
            seed: ran.seed,
        });
        assert_eq!(ran.stdins, [want.unwrap()]);
    }
}

/// 수정 쪽 본문 합이 상한을 넘으면 실행하지 않고 failed 하나(started 없음), limit 은 KiB(T15.7).
#[test]
fn t15_7_edit_total_over_limit_fails_before_started() {
    let dir = TempDir::new("total");
    let big = "x".repeat(50_000);
    for name in ["a-big", "b-big", "c-big"] {
        dir.put(name, "auto", "edit", true, &big);
    }
    let ran = go(&dir, json!([]));
    assert_eq!(kinds(&ran.events), ["failed"], "{:?}", ran.events);
    assert_eq!(ran.events[0]["error"]["code"], "E_SKILL_TOTAL");
    let limit = popeditor_core::limits::get().skills_request_max_bytes >> 10;
    let params = json!({ "limit": limit.to_string() });
    assert_eq!(ran.events[0]["error"]["params"], params);
    assert!(ran.stdins.is_empty(), "CLI not run");
}

/// 칩이 없는 이름·생성 전용·꺼짐이면 몰래 빼지 않고 실행 전 E_FORMAT field `skills`.
#[test]
fn edit_chip_missing_generate_only_or_off_fails_before_started() {
    let dir = TempDir::new("chips");
    dir.put("g-gen", "manual", "generate", true, "g");
    dir.put("f-off", "manual", "edit", false, "f");
    for chip in ["missing", "g-gen", "f-off"] {
        let ran = go(&dir, json!([chip]));
        assert_eq!(kinds(&ran.events), ["failed"], "{chip}: {:?}", ran.events);
        let error = &ran.events[0]["error"];
        assert_eq!(error["code"], "E_FORMAT", "{chip}");
        let params = json!({ "field": "L_FIELD_SKILLS", "example": "L_SKILL_CHIP_EXAMPLE" });
        assert_eq!(error["params"], params, "{chip}");
        assert!(ran.stdins.is_empty(), "{chip}: CLI not run");
    }
}

/// 칩 개수(내 스킬 상한 + 기본 스킬 수)·이름 글자 수를 넘으면 자리를 잡기 전에 E_FORMAT field `L_FIELD_SKILLS`(생성과 같은 규칙).
#[test]
fn accept_edit_checks_chip_count_and_name_length_before_slot() {
    let limits = popeditor_core::limits::get();
    let names = |n: usize, len: usize| json!(vec!["가".repeat(len); n]);
    let bad = AppError::new(
        ErrorCode::Format,
        &[
            ("field", "L_FIELD_SKILLS"),
            ("example", "L_SKILL_CHIP_EXAMPLE"),
        ],
    );
    let (max_n, max_len) = (
        limits.skills_mine_max + BUILTIN_COUNT,
        limits.skill_name_max_chars,
    );
    let store = JobStore::new();
    for skills in [names(max_n + 1, 1), names(1, max_len + 1)] {
        let got = accept_edit(&store, &request(skills)).map(|j| j.slot.id);
        assert_eq!(got, Err(bad.clone()));
    }
    let edge = accept_edit(&store, &request(names(max_n, max_len)));
    assert!(edge.is_ok(), "limits accepted and slot was still free");
}
