// 생성 요청 스킬 배선 시험(commands.rs 의 `mod skills_tests`): T15.5 칩·자동 스킬 → 지시문 스킬 구역의 집합·순서,
// T15.7 합계 초과·칩 오류는 실행 전 failed 하나, 칩 개수·이름 길이 경계 검사. 스킬은 gather 와 같은 `for_request` 로 읽는다.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use popeditor_core::{Preset, Template};
use serde_json::{json, Value};

use super::super::lifecycle::Inputs;
use super::*;
use crate::ai::run::{RunError, RunInput};
use crate::ai::{self, Login, Plan, StatusRow};
use crate::settings::SettingsStore;
use crate::skills::{for_request, Picked, Place};

const BUILTIN: &str = include_str!("../../resources/templates/builtin.json");
const TEMPLATE: &str = "builtin-sale-portrait";

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-jobs-skills-{pid}-{name}"));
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

/// claude 사용 가능(키링 항목 없음), 템플릿은 직접 고름. 스킬은 호출부가 채운다.
fn inputs(skills: Vec<Picked>) -> Inputs {
    let row = StatusRow {
        id: "claude",
        installed: true,
        login: Login::LoggedIn,
        plan: Plan::Paid,
        image_input: true,
    };
    let all: Vec<Template> = serde_json::from_str(BUILTIN).unwrap();
    Inputs {
        preset: preset(),
        templates: Vec::new(),
        chosen: all.into_iter().find(|t| t.id == TEMPLATE),
        board: ai::board(&ai::Inputs {
            rows: Some(&[row]),
            keys: &BTreeMap::new(),
            non_sub: &[],
            logging_in: None,
            disabled: &[],
            order: &["claude".to_owned()],
        }),
        choices: BTreeMap::new(),
        skills,
    }
}

/// 화면이 보내는 JSON. `skills` 가 null 이면 칸을 빼고 보낸다(옛 요청).
fn request(skills: Value) -> GenerateRequest {
    let mut body = json!({ "presetId": "0123456789abcdef", "prompt": "봄 세일 30%",
        "templateId": TEMPLATE, "count": 1, "provider": "claude" });
    if !skills.is_null() {
        body["skills"] = skills;
    }
    serde_json::from_value(body).unwrap()
}

fn no_tmp(_: &str) -> Option<Attached> {
    None
}

/// stdin 문서의 `<data>` 템플릿 뼈대를 그대로 채운 응답(`Run` 대역은 봉투를 벗긴 본문을 돌려준다).
fn designs(stdin: &str) -> String {
    let (_, rest) = stdin.split_once("<data>\n").unwrap();
    let (body, _) = rest.split_once("\n</data>").unwrap();
    let data: Value = serde_json::from_str(body).unwrap();
    let list: Vec<Value> = (data["designs"].as_array().unwrap().iter())
        .map(|id| {
            let elements = &data["templates"][id.as_str().unwrap()]["elements"];
            json!({ "template": id, "background": "#FFFFFF", "elements": elements })
        })
        .collect();
    json!({ "designs": list }).to_string()
}

/// accept → 스킬 고르기(gather 와 같은 호출) → run_job. 이벤트(JSON)와 실행마다 받은 stdin.
fn go(dir: &TempDir, skills: Value) -> (Vec<Value>, Vec<String>) {
    let req = request(skills);
    let store = JobStore::new();
    let job = accept(&store, &req, &no_tmp).expect("accepted");
    let (skill_store, settings) = (SkillStore::new(&dir.0), SettingsStore::load(&dir.0));
    let picked = for_request(&skill_store, &settings, Place::Generate, &req.skills);
    let seen = RefCell::new(Vec::new());
    let run = |input: &RunInput| -> Result<String, RunError> {
        seen.borrow_mut().push(input.stdin.clone());
        Ok(designs(&input.stdin))
    };
    let mut events = Vec::new();
    let mut emit = |e: JobEvent| events.push(serde_json::to_value(e).unwrap());
    run_job(&store, job, &req, picked.map(inputs), &run, &mut emit);
    assert!(accept(&store, &req, &no_tmp).is_ok(), "slot freed");
    (events, seen.into_inner())
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|e| e["type"].as_str().unwrap()).collect()
}

/// 스킬 구역의 스킬 순서: 내 스킬은 이름, 그 밖(기본 스킬)은 `builtin`.
fn blocks(stdin: &str) -> Vec<String> {
    let found = stdin.split("<skill-").skip(1).map(|block| {
        let name = block
            .split_once("BODY:")
            .and_then(|(_, r)| r.split_once(':'));
        name.map_or("builtin", |(n, _)| n).to_owned()
    });
    found.collect()
}

/// 자동(켜짐·생성 맞음, 목록 순) → 칩만으로 고른 것(고른 순), 대소문자 다른 칩은 한 번만.
/// 수정 전용·꺼짐·부를 때만(칩 없음)은 빠진다. 기본 스킬 칩도 고른 자리에 들어간다(T15.5).
#[test]
fn t15_5_generate_puts_auto_then_chips_in_order_once_each() {
    let dir = TempDir::new("order");
    dir.put("brand-tone", "auto", "generate", true, "tone");
    dir.put("c-auto-both", "auto", "generate,edit", true, "both");
    dir.put("a-edit-auto", "auto", "edit", true, "edit only");
    dir.put("b-off", "auto", "generate", false, "off");
    dir.put("z-manual", "manual", "generate,edit", true, "z");
    dir.put("m-manual", "manual", "generate", true, "m");
    dir.put("n-unpicked", "manual", "generate", true, "n");
    let chips = json!([
        "sale-copy",
        "z-manual",
        "BRAND-TONE",
        "m-manual",
        "z-manual"
    ]);
    let (events, stdins) = go(&dir, chips);
    assert_eq!(kinds(&events), ["started", "done"], "{events:?}");
    let want = [
        "brand-tone",
        "c-auto-both",
        "builtin",
        "z-manual",
        "m-manual",
    ];
    assert_eq!(blocks(&stdins[0]), want);
}

/// 켜 둔 스스로 쓰기 스킬은 칩 없이도 들어가고, 넣을 스킬이 없으면(옛 요청·기본 스킬은 부를 때만) 구역이 없다.
#[test]
fn t15_5_auto_skill_without_chips_and_no_block_without_skills() {
    let dir = TempDir::new("auto");
    let (events, stdins) = go(&dir, Value::Null);
    assert_eq!(kinds(&events), ["started", "done"], "{events:?}");
    assert!(!stdins[0].contains("<skill-"), "no skill block");
    assert!(!stdins[0].contains("[참고 스킬]"), "no skill header");
    dir.put("brand-tone", "auto", "generate", true, "tone");
    let (_, stdins) = go(&dir, json!([]));
    assert_eq!(blocks(&stdins[0]), ["brand-tone"]);
    assert!(stdins[0].contains("[참고 스킬]"));
}

/// 본문 합이 상한을 넘으면 실행하지 않고 failed 하나(started 없음), limit 은 KiB(T15.7).
#[test]
fn t15_7_total_over_limit_fails_before_started() {
    let dir = TempDir::new("total");
    let big = "x".repeat(50_000);
    for name in ["a-big", "b-big", "c-big"] {
        dir.put(name, "auto", "generate", true, &big);
    }
    let (events, stdins) = go(&dir, json!([]));
    assert_eq!(kinds(&events), ["failed"], "{events:?}");
    assert_eq!(events[0]["error"]["code"], "E_SKILL_TOTAL");
    let limit = popeditor_core::limits::get().skills_request_max_bytes >> 10;
    assert_eq!(
        events[0]["error"]["params"],
        json!({ "limit": limit.to_string() })
    );
    assert!(stdins.is_empty(), "CLI not run");
}

/// 칩이 없는 이름·쓰는 곳 다름(수정 전용)·꺼짐이면 몰래 빼지 않고 실행 전 E_FORMAT field `skills`.
#[test]
fn chip_missing_wrong_place_or_off_fails_before_started() {
    let dir = TempDir::new("chips");
    dir.put("e-edit", "manual", "edit", true, "e");
    dir.put("f-off", "manual", "generate", false, "f");
    for chip in ["missing", "e-edit", "f-off"] {
        let (events, stdins) = go(&dir, json!([chip]));
        assert_eq!(kinds(&events), ["failed"], "{chip}: {events:?}");
        let error = &events[0]["error"];
        assert_eq!(error["code"], "E_FORMAT", "{chip}");
        let params = json!({ "field": "L_FIELD_SKILLS", "example": "L_SKILL_CHIP_EXAMPLE" });
        assert_eq!(error["params"], params, "{chip}");
        assert!(stdins.is_empty(), "{chip}: CLI not run");
    }
}

/// 칩 개수(내 스킬 상한 + 기본 스킬 수)·이름 글자 수를 넘으면 자리를 잡기 전에 E_FORMAT field `L_FIELD_SKILLS`.
#[test]
fn accept_checks_chip_count_and_name_length_before_slot() {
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
        let got = accept(&store, &request(skills), &no_tmp).map(|j| j.id);
        assert_eq!(got, Err(bad.clone()));
    }
    let edge = accept(&store, &request(names(max_n, max_len)), &no_tmp);
    assert!(edge.is_ok(), "limits accepted and slot was still free");
}
