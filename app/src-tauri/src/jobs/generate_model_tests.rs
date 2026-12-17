// jobs generate 모델·강도 테스트(generate.rs 의 `mod model_tests`, spec F5 입력 모델·추론 강도·T5.12 백엔드 부분):
// 실행 대상 제공자의 설정값이 RunInput 으로 가고, 요청 choice 는 실행 대상이 choice.provider 일 때만
// 그 카탈로그로 검사해 이번 요청만 덮는다(다르면 버리고 설정값).
use super::tests::{designs, preset, request, Env};
use super::*;
use crate::ai::model::Effort;
use crate::ai::{Login, Plan, StatusRow};
use std::cell::RefCell;

/// 설정값: claude 는 sonnet·높음, codex 는 읽기 정규화 기본값.
fn settings() -> BTreeMap<String, ModelChoice> {
    let claude = model::validate("claude", Some("claude-sonnet-5-5"), Some("high")).unwrap();
    let codex = model::normalize("codex", None, None);
    [("claude".to_owned(), claude), ("codex".to_owned(), codex)].into()
}

/// 실행마다 (제공자, 선택값)을 적는 Run 대역과 결과.
fn go(env: &Env, req: Request) -> (Result<Generated, Failure>, Vec<(String, ModelChoice)>) {
    let seen = RefCell::new(Vec::new());
    let run = |input: &RunInput| {
        seen.borrow_mut()
            .push((input.provider.clone(), input.choice));
        Ok(designs(&input.stdin, 3, None))
    };
    let result = generate(req, &env.p(), &run, &mut |_| {});
    (result, seen.into_inner())
}

fn pick(provider: &str, model: Option<&str>, effort: Option<&str>) -> ChoiceRequest {
    ChoiceRequest {
        provider: provider.to_owned(),
        model: model.map(str::to_owned),
        effort: effort.map(str::to_owned),
    }
}

fn format_error(field: &str, example: &str) -> Option<Failure> {
    let params = [("field", field), ("example", example)];
    Some(Failure::Refused(AppError::new(ErrorCode::Format, &params)))
}

#[test]
fn settings_choice_of_the_named_provider_goes_to_run() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let req = Request {
        provider: "claude",
        choices: settings(),
        ..request(&p)
    };
    let (result, seen) = go(&env, req);
    assert!(result.is_ok());
    let want = ModelChoice {
        model: Some("claude-sonnet-5-5"),
        effort: Some(Effort::High),
    };
    assert_eq!(seen, [("claude".to_owned(), want)]);
}

#[test]
fn request_choice_overrides_settings_for_that_request_only() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let pick = pick("claude", Some("claude-haiku-5-5"), Some("max"));
    let named = |choice| Request {
        provider: "claude",
        choices: settings(),
        choice,
        ..request(&p)
    };
    let (first, seen) = go(&env, named(Some(&pick)));
    let (second, again) = go(&env, named(None));
    assert!(first.is_ok() && second.is_ok());
    let haiku = ModelChoice {
        model: Some("claude-haiku-5-5"),
        effort: Some(Effort::Max),
    };
    assert_eq!(seen[0].1, haiku);
    // 다음 요청(choice 없음)은 설정값 그대로.
    assert_eq!(again[0].1, settings()["claude"]);
}

#[test]
fn request_choice_outside_catalog_is_format_error_without_running() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let sonnet = Some("claude-sonnet-5-5");
    let cases = [
        (
            Some("claude-x"),
            Some("low"),
            format_error("model", "L_AI_MODEL_DEFAULT"),
        ),
        (
            Some("-p"),
            Some("low"),
            format_error("model", "L_AI_MODEL_DEFAULT"),
        ),
        (sonnet, Some("ultra"), format_error("effort", "low")),
        (sonnet, None, format_error("effort", "low")),
        (
            None,
            Some("high"),
            format_error("model", "claude-sonnet-5-5"),
        ),
    ];
    for (model, effort, want) in cases {
        let pick = pick("claude", model, effort);
        let req = Request {
            provider: "claude",
            choice: Some(&pick),
            ..request(&p)
        };
        let (result, seen) = go(&env, req);
        assert_eq!(result.err(), want, "{model:?} {effort:?}");
        assert!(seen.is_empty(), "CLI must not run");
    }
}

/// T18.6(요청 경계): agy 바탕에 없는 강도(carbon·xhigh)는 E_FORMAT, 실행 0회.
#[test]
fn t18_6_agy_choice_effort_outside_base_is_format_error_without_running() {
    let row = StatusRow {
        id: "agy",
        installed: true,
        login: Login::LoggedIn,
        plan: Plan::Paid,
        image_input: true,
    };
    let board = crate::ai::board(&crate::ai::Inputs {
        rows: Some(&[row]),
        keys: &BTreeMap::new(),
        non_sub: &[],
        logging_in: None,
        disabled: &[],
        order: &["agy".to_owned()],
    });
    let raw = ["low", "medium", "high"].map(|e| format!("gemini-4-carbon-{e}"));
    crate::ai::fetched::put("agy", raw.to_vec()).expect("carbon list");
    let (p, runs) = (preset(), RefCell::new(0));
    let pick = pick("agy", Some("gemini-4-carbon"), Some("xhigh"));
    let req = Request {
        provider: "agy",
        choice: Some(&pick),
        ..request(&p)
    };
    let run = |input: &RunInput| {
        *runs.borrow_mut() += 1;
        Ok(designs(&input.stdin, 3, None))
    };
    let result = generate(req, &Providers { board: &board }, &run, &mut |_| {});
    assert_eq!(result.err(), format_error("effort", "low"));
    assert_eq!(runs.into_inner(), 0);
}

/// 자동: claude 로그인 만료로 codex 가 실행 대상이면 codex 의 설정값. 화면이 claude 값을 보여 준 choice 는 버린다.
#[test]
fn auto_uses_the_values_of_the_provider_that_actually_runs() {
    let (p, env) = (preset(), Env::new(Login::Expired));
    let auto = |choice| Request {
        choices: settings(),
        choice,
        ..request(&p)
    };
    let (result, seen) = go(&env, auto(None));
    assert_eq!(result.ok().map(|g| g.provider), Some("codex"));
    let codex = settings()["codex"];
    assert_eq!(seen, [("codex".to_owned(), codex)]);
    let shown_claude = pick("claude", Some("claude-sonnet-5-5"), Some("max"));
    let (result, seen) = go(&env, auto(Some(&shown_claude)));
    assert_eq!(result.ok().map(|g| g.provider), Some("codex"));
    assert_eq!(seen, [("codex".to_owned(), codex)]);
}

/// 자동이 화면 표시 제공자(claude)로 판정되면 choice 를 적용하고, 그 카탈로그 밖이면 E_FORMAT.
#[test]
fn auto_applies_choice_when_runner_matches_the_shown_provider() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let auto = |choice| Request {
        choices: settings(),
        choice,
        ..request(&p)
    };
    let shown = pick("claude", Some("claude-haiku-5-5"), Some("low"));
    let (result, seen) = go(&env, auto(Some(&shown)));
    assert_eq!(result.ok().map(|g| g.provider), Some("claude"));
    let want = ModelChoice {
        model: Some("claude-haiku-5-5"),
        effort: Some(Effort::Low),
    };
    assert_eq!(seen, [("claude".to_owned(), want)]);
    let outside = pick("claude", Some("claude-x"), Some("low"));
    let (result, seen) = go(&env, auto(Some(&outside)));
    assert_eq!(result.err(), format_error("model", "L_AI_MODEL_DEFAULT"));
    assert!(seen.is_empty(), "CLI must not run");
}

/// choice.provider 가 모르는 id 면 실행 대상과 상관없이 E_FORMAT(실행 안 함).
#[test]
fn unknown_choice_provider_is_format_error() {
    let (p, env) = (preset(), Env::new(Login::LoggedIn));
    let unknown = pick("gemini", None, None);
    for provider in [AUTO, "claude"] {
        let req = Request {
            provider,
            choice: Some(&unknown),
            ..request(&p)
        };
        let (result, seen) = go(&env, req);
        let want = format_error("provider", "claude");
        assert_eq!(result.err(), want, "{provider}");
        assert!(seen.is_empty(), "CLI must not run");
    }
}
