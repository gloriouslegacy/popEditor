// jobs generate 모델·강도 테스트(generate.rs 의 `mod model_tests`, spec F5 입력 모델·추론 강도·T5.12 백엔드 부분):
// 실행 대상 제공자의 설정값이 RunInput 으로 가고, 요청 choice 는 그 제공자 카탈로그로 검사해 이번 요청만 덮는다.
use super::tests::{designs, preset, request, Env};
use super::*;
use crate::ai::model::Effort;
use crate::ai::Login;
use std::cell::RefCell;

/// 설정값: claude 는 sonnet·높음, codex 는 기본값(인자 없음).
fn settings() -> BTreeMap<String, ModelChoice> {
    let claude = model::validate("claude", Some("claude-sonnet-5-5"), Some("high")).unwrap();
    let codex = model::validate("codex", None, None).unwrap();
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
    let pick = ChoiceRequest {
        model: Some("claude-haiku-5-5".to_owned()),
        effort: Some("max".to_owned()),
    };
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
    let cases = [
        (
            Some("claude-x"),
            Some("low"),
            format_error("model", "CLI 기본값"),
        ),
        (Some("-p"), Some("low"), format_error("model", "CLI 기본값")),
        (None, Some("ultra"), format_error("effort", "low")),
        (None, None, format_error("effort", "low")),
    ];
    for (model, effort, want) in cases {
        let pick = ChoiceRequest {
            model: model.map(str::to_owned),
            effort: effort.map(str::to_owned),
        };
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

/// 자동: claude 로그인 만료로 codex 가 실행 대상이면 codex 의 설정값, 요청 choice 도 codex 카탈로그로 검사한다.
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
    let none = ModelChoice {
        model: None,
        effort: None,
    };
    assert_eq!(seen, [("codex".to_owned(), none)]);
    let claude_only = ChoiceRequest {
        model: Some("claude-sonnet-5-5".to_owned()),
        effort: None,
    };
    let (result, seen) = go(&env, auto(Some(&claude_only)));
    assert_eq!(result.err(), format_error("model", "CLI 기본값"));
    assert!(seen.is_empty());
}
