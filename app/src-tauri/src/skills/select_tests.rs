// 요청에 넣을 스킬 고르기 시험(select.rs 의 `mod tests`): T15.5 쓰는 때 × 쓰는 곳 × 켜기 × 칩의 집합·순서 ·
// T15.7 합계 상한. 사례는 화면 pick.test 와 함께 읽는 공유 고정값이 원천이다.
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

use super::*;
use crate::skills::frontmatter::Meta;

const FIXTURE: &str = include_str!("../../../shared/fixtures/skills/select.json");

/// 테스트마다 다른 데이터 폴더(끝나면 지움).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-skill-select-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}

#[derive(Deserialize)]
struct Fixture {
    lists: BTreeMap<String, Vec<Row>>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    name: String,
    builtin: bool,
    enabled: bool,
    when: String,
    #[serde(rename = "where")]
    place: Vec<String>,
    body_bytes: usize,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    list: String,
    place: String,
    chips: Vec<String>,
    expect: serde_json::Value,
}

fn skill(row: &Row) -> Skill {
    let has = |p: &str| row.place.iter().any(|x| x == p);
    let place = match (has("generate"), has("edit")) {
        (true, true) => Where::Both,
        (true, false) => Where::Generate,
        (false, true) => Where::Edit,
        (false, false) => panic!("fixture skill {} has no place", row.name),
    };
    let when = match row.when.as_str() {
        "auto" => When::Auto,
        "manual" => When::Manual,
        other => panic!("fixture skill {} when {other}", row.name),
    };
    Skill {
        meta: Meta {
            name: row.name.clone(),
            description: String::new(),
            title: row.name.clone(),
            when,
            place,
            enabled: row.enabled,
        },
        body: "a".repeat(row.body_bytes),
        builtin: row.builtin,
    }
}

fn outcome(result: Result<Vec<&Skill>, AppError>) -> serde_json::Value {
    match result {
        Ok(skills) => {
            let names: Vec<&str> = skills.iter().map(|s| s.meta.name.as_str()).collect();
            serde_json::json!({ "names": names })
        }
        Err(e) => {
            let v = serde_json::to_value(&e).expect("AppError serializes");
            serde_json::json!({ "error": v["code"], "params": v["params"] })
        }
    }
}

#[test]
fn shared_fixture_cases_match() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("select.json parses");
    assert!(fixture.cases.len() >= 14, "fixture lost cases");
    let mut wrong = Vec::new();
    for case in &fixture.cases {
        let rows = &fixture.lists[&case.list];
        let list: Vec<Skill> = rows.iter().map(skill).collect();
        let place = match case.place.as_str() {
            "generate" => Place::Generate,
            "edit" => Place::Edit,
            other => panic!("case {} place {other}", case.name),
        };
        let got = outcome(select(&list, place, &case.chips));
        if got != case.expect {
            wrong.push(format!("{}: got {got} want {}", case.name, case.expect));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn total_limit_is_request_max_in_kib() {
    let max = limits::get().skills_request_max_bytes;
    let mut row = Row {
        name: "huge".to_owned(),
        builtin: false,
        enabled: true,
        when: "auto".to_owned(),
        place: vec!["edit".to_owned()],
        body_bytes: max,
    };
    let at_max = [skill(&row)];
    assert_eq!(select(&at_max, Place::Edit, &[]).expect("at max").len(), 1);
    row.body_bytes = max + 1;
    let over = [skill(&row)];
    let err = select(&over, Place::Edit, &[]).expect_err("over max");
    let want = AppError::new(ErrorCode::SkillTotal, &[("limit", "128")]);
    assert_eq!(err.to_string(), want.to_string());
}

#[test]
fn for_request_gives_korean_builtin_title_and_body() {
    let dir = TempDir::new("builtin-title");
    let (store, settings) = (SkillStore::new(&dir.0), SettingsStore::load(&dir.0));
    let chips = ["sale-copy".to_owned()];
    let got = for_request(&store, &settings, Place::Generate, &chips).expect("pick");
    let sale = builtin::get("sale-copy").expect("builtin");
    let want = Picked {
        title: text_in(Lang::Ko, "L_SKILL_BUILTIN_SALE_COPY_TITLE").to_owned(),
        body: sale.body.to_owned(),
    };
    assert_eq!(got, [want]);
    assert!(for_request(&store, &settings, Place::Edit, &[])
        .expect("no chips")
        .is_empty());
}

#[test]
fn picked_keeps_my_skill_title() {
    let mut mine = skill(&Row {
        name: "brand-tone".to_owned(),
        builtin: false,
        enabled: true,
        when: "auto".to_owned(),
        place: vec!["generate".to_owned()],
        body_bytes: 3,
    });
    mine.meta.title = "Brand tone".to_owned();
    assert_eq!(
        picked(&mine),
        Picked {
            title: "Brand tone".to_owned(),
            body: "aaa".to_owned()
        }
    );
}
