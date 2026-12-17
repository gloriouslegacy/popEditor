use super::*;

fn strs(args: Vec<OsString>) -> Vec<String> {
    args.into_iter().map(|a| a.into_string().unwrap()).collect()
}

/// T2.9: CLI 기본값이면 모델 인자 없음, 지원 안 함이면 강도 인자 없음.
#[test]
fn args_only_for_set_values() {
    let pick = |model, effort| ModelChoice { model, effort };
    let sonnet_high = pick(Some("claude-sonnet-5-5"), Some(Effort::High));
    let want = ["--model", "claude-sonnet-5-5", "--effort", "high"];
    assert_eq!(strs(args("claude", &sonnet_high)), want);
    let opus = pick(Some("claude-opus-5-5"), None);
    assert_eq!(strs(args("claude", &opus)), ["--model", "claude-opus-5-5"]);
    assert!(args("agy", &normalize("agy", None, None)).is_empty());
    let luna = ["-m", "gpt-6-luna", "-c", "model_reasoning_effort=medium"];
    assert_eq!(strs(args("codex", &normalize("codex", None, None))), luna);
    let codex = [
        "-m",
        "claude-sonnet-5-5",
        "-c",
        "model_reasoning_effort=high",
    ];
    assert_eq!(strs(args("codex", &sonnet_high)), codex);
    let agy = ["--model", "claude-sonnet-5-5"];
    assert_eq!(strs(args("agy", &sonnet_high)), agy);
}

#[test]
fn efforts_map_to_cli_values() {
    let got: Vec<_> = ALL_EFFORTS.iter().map(|e| e.as_str()).collect();
    assert_eq!(got, ["low", "medium", "high", "xhigh", "max"]);
    let json = serde_json::to_string(&ALL_EFFORTS).unwrap();
    assert_eq!(json, r#"["low","medium","high","xhigh","max"]"#);
}

/// 목록 밖·미지원 값은 기본으로(오류 없음). 빈 값도 기본: codex 는 Luna·보통, agy 는 지정 안 함(claude 는 T18.1).
#[test]
fn normalize_falls_back_to_defaults() {
    let low = Some(Effort::Low);
    let n = normalize;
    let none = ModelChoice {
        model: None,
        effort: None,
    };
    assert_eq!(n("agy", None, Some("low")), none);
    let luna = |effort| ModelChoice {
        model: Some("gpt-6-luna"),
        effort,
    };
    assert_eq!(n("codex", None, None), luna(Some(Effort::Medium)));
    let odd = n("codex", Some("gpt-6.2-sol"), Some("ultra"));
    assert_eq!(odd, luna(Some(Effort::Medium)));
    let kept = n("codex", Some("gpt-6.3-astra"), Some("max"));
    assert_eq!(
        (kept.model, kept.effort),
        (Some("gpt-6.3-astra"), Some(Effort::Max))
    );
    assert_eq!(n("codex", Some("gpt-6-luna"), Some("low")), luna(low));
}

#[test]
fn validate_rejects_outside_catalog() {
    let ok = validate("claude", Some("claude-sonnet-5-5"), Some("xhigh")).unwrap();
    assert_eq!(
        (ok.model, ok.effort),
        (Some("claude-sonnet-5-5"), Some(Effort::Xhigh))
    );
    let codex = validate("codex", None, Some("medium")).unwrap();
    assert_eq!(codex, normalize("codex", None, None));
    let err = |field, example| {
        Err(AppError::new(
            ErrorCode::Format,
            &[("field", field), ("example", example)],
        ))
    };
    let model_err = err("model", "L_AI_MODEL_DEFAULT");
    assert_eq!(validate("claude", Some("claude-x"), Some("low")), model_err);
    assert_eq!(validate("claude", Some("sonnet"), Some("low")), model_err);
    assert_eq!(validate("claude", Some("-p"), Some("low")), model_err);
    let sonnet = Some("claude-sonnet-5-5");
    assert_eq!(
        validate("claude", sonnet, Some("ultra")),
        err("effort", "low")
    );
    assert_eq!(
        validate("claude", sonnet, Some("LOW")),
        err("effort", "low")
    );
    assert_eq!(validate("claude", sonnet, None), err("effort", "low"));
    let codex_model = validate("codex", Some("claude-sonnet-5-5"), Some("low"));
    assert_eq!(codex_model, model_err);
    assert_eq!(validate("codex", None, None), err("effort", "low"));
    assert_eq!(validate("agy", None, Some("low")), err("effort", "null"));
}

fn read_codex(list: &[(&str, &str)]) {
    let named = (list.iter())
        .map(|(i, n)| (i.to_string(), Some(n.to_string())))
        .collect();
    fetched::put_named("codex", named).expect("codex registry");
}

/// 읽은 codex 목록이 있으면 그 목록만: 예비 목록에만 있는 모델은 목록 밖 → Luna·보통, Luna 가 없으면 첫 모델.
#[test]
fn codex_read_list_replaces_fallback() {
    read_codex(&[
        ("gpt-6-luna", "GPT-6-Luna"),
        ("gpt-5.6-luna", "GPT-5.6-Luna"),
    ]);
    assert_eq!(models("codex"), ["gpt-6-luna", "gpt-5.6-luna"]);
    let luna = ModelChoice {
        model: Some("gpt-6-luna"),
        effort: Some(Effort::Medium),
    };
    assert_eq!(normalize("codex", Some("gpt-6.2-astra"), None), luna);
    assert_eq!(
        normalize("codex", Some("gpt-6.2-astra"), Some("medium")),
        luna
    );
    let astra = validate("codex", Some("gpt-6.2-astra"), Some("medium"));
    let outside = [("field", "model"), ("example", "L_AI_MODEL_DEFAULT")];
    assert_eq!(astra, Err(AppError::new(ErrorCode::Format, &outside)));
    assert_eq!(validate("codex", None, Some("medium")).unwrap(), luna);
    let old = validate("codex", Some("gpt-5.6-luna"), Some("max")).unwrap();
    assert_eq!(
        (old.model, old.effort),
        (Some("gpt-5.6-luna"), Some(Effort::Max))
    );
    read_codex(&[("gpt-5.6-luna", "GPT-5.6-Luna"), ("gpt-5.5", "GPT-5.5")]);
    let first = normalize("codex", None, None);
    assert_eq!(
        (first.model, first.effort),
        (Some("gpt-5.6-luna"), Some(Effort::Medium))
    );
    assert!(!cli_default("codex"));
}

#[test]
fn codex_without_read_list_uses_fallback() {
    assert_eq!(models("codex"), catalog("codex").models);
    let astra = normalize("codex", Some("gpt-6.2-astra"), Some("high"));
    assert_eq!(
        (astra.model, astra.effort),
        (Some("gpt-6.2-astra"), Some(Effort::High))
    );
}

/// 실행 때 강도 낮춤: 지원 안 하면 그보다 낮은 지원 강도 중 가장 높은 값, 없으면 첫 값, 정보 없으면 그대로.
#[test]
fn codex_effort_lowered_to_model_support() {
    use Effort::*;
    assert_eq!(lowered(&[Low, Medium, High, Xhigh], Max), Xhigh);
    assert_eq!(lowered(&[Low, High], Xhigh), High);
    assert_eq!(lowered(&[Medium], Low), Medium);
    assert_eq!(lowered(&[Low, High], High), High);
    assert_eq!(lowered(&[], Max), Max);
    read_codex(&[("gpt-6-luna", "GPT-6-Luna")]);
    assert!(supported("codex", Some("gpt-6-luna")).is_empty());
    let max = ModelChoice {
        model: Some("gpt-6-luna"),
        effort: Some(Max),
    };
    let want = ["-m", "gpt-6-luna", "-c", "model_reasoning_effort=max"];
    assert_eq!(strs(args("codex", &max)), want);
}

/// T14.5: 모델·강도 형식 오류 params 는 키·값만 — 한글 0.
#[test]
fn format_error_params_have_no_hangul() {
    let hangul = |c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}');
    for e in [
        validate("claude", Some("-p"), Some("low")),
        validate("claude", None, None),
        validate("agy", None, Some("low")),
    ] {
        let wire = serde_json::to_value(e.unwrap_err()).expect("serializes");
        let params = wire["params"].to_string();
        assert!(!params.chars().any(hangul), "{params}");
    }
}

#[test]
fn catalogs_per_provider() {
    let claude = catalog("claude");
    let models = [
        "claude-opus-5-5",
        "claude-sonnet-5-5",
        "claude-haiku-5-5",
        "claude-fable-5-2",
    ];
    assert_eq!(
        (claude.models, claude.efforts),
        (&models[..], &ALL_EFFORTS[..])
    );
    let codex = catalog("codex");
    let models = ["gpt-6-luna", "gpt-6.2-astra", "gpt-6.3-astra"];
    assert_eq!(
        (codex.models, codex.efforts),
        (&models[..], &ALL_EFFORTS[..])
    );
    let agy = catalog("agy");
    assert!(agy.models.is_empty() && agy.efforts.is_empty());
    assert!(!cli_default("codex"));
}

/// T18.1: claude 는 `CLI 기본값` 없음 — 빈 값·목록 밖 모델은 Sonnet(강도는 맞는 옛 값, 아니면 높음),
/// 저장·요청 경계의 모델 null 은 E_FORMAT, 실행 인자는 늘 `--model`·`--effort`.
#[test]
fn t18_1_claude_defaults_to_sonnet_high_without_cli_default() {
    let sonnet = |effort| ModelChoice {
        model: Some("claude-sonnet-5-5"),
        effort: Some(effort),
    };
    assert_eq!(normalize("claude", None, None), sonnet(Effort::High));
    let old = normalize("claude", None, Some("medium"));
    assert_eq!(old, sonnet(Effort::Medium));
    let odd = normalize("claude", Some("claude-x"), Some("ultra"));
    assert_eq!(odd, sonnet(Effort::High));
    let kept = normalize("claude", Some("claude-haiku-5-5"), Some("max"));
    assert_eq!(
        (kept.model, kept.effort),
        (Some("claude-haiku-5-5"), Some(Effort::Max))
    );
    let null = [("field", "model"), ("example", "claude-sonnet-5-5")];
    let err = Err(AppError::new(ErrorCode::Format, &null));
    assert_eq!(validate("claude", None, Some("high")), err);
    assert_eq!(validate("claude", None, None), err);
    assert!(!cli_default("claude"));
    let want = ["--model", "claude-sonnet-5-5", "--effort", "high"];
    assert_eq!(strs(args("claude", &normalize("claude", None, None))), want);
}
