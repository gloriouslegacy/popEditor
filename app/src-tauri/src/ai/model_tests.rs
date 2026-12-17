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
    assert!(args("agy", &sonnet_high).is_empty());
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

/// T18.6: HTTP 연결은 카탈로그 모델 항목의 강도(google Neon·Hydrogen xhigh 받음, Carbon xhigh·Neon max 는 E_FORMAT),
/// 카탈로그에 없는 등록부 모델은 연결 공통 강도(low~high). 읽기 정규화도 같은 강도.
#[test]
fn t18_6_http_validate_uses_catalog_model_efforts() {
    let ok = validate("google", Some("gemini-4-neon"), Some("xhigh")).unwrap();
    assert_eq!(ok, pick("gemini-4-neon", Some(Effort::Xhigh)));
    assert!(validate("google", Some("gemini-4-hydrogen"), Some("xhigh")).is_ok());
    let err = Err(AppError::new(
        ErrorCode::Format,
        &[("field", "effort"), ("example", "low")],
    ));
    assert_eq!(
        validate("google", Some("gemini-4-carbon"), Some("xhigh")),
        err
    );
    assert_eq!(validate("google", Some("gemini-4-neon"), Some("max")), err);
    fetched::put("google", vec!["gemini-9-zeta".into()]).expect("google registry");
    assert_eq!(
        validate("google", Some("gemini-9-zeta"), Some("xhigh")),
        err
    );
    let kept = normalize("google", Some("gemini-4-neon"), Some("xhigh"));
    assert_eq!(kept, pick("gemini-4-neon", Some(Effort::Xhigh)));
    let carbon = normalize("google", Some("gemini-4-carbon"), Some("xhigh"));
    assert_eq!(carbon, pick("gemini-4-carbon", Some(Effort::Low)));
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
    assert!(!fetched::efforts("codex").contains_key("gpt-6-luna"));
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

/// agy 목록을 CLI id 그대로 등록부에 넣는다(이름은 비움 — 나누기는 등록부가 한다).
fn read_agy(ids: &[&str]) {
    let raw = ids.iter().map(|i| (i.to_string(), None)).collect();
    fetched::put_named("agy", raw).expect("agy registry");
}

fn pick(model: &'static str, effort: Option<Effort>) -> ModelChoice {
    ModelChoice {
        model: Some(model),
        effort,
    }
}

const CARBON: [&str; 4] = [
    "gemini-4-carbon-low",
    "gemini-4-carbon-medium",
    "gemini-4-carbon-high",
    "gemini-flash",
];

/// T18.3: 저장·요청 경계는 목록의 바탕·그 바탕의 강도만(강도 없는 바탕은 null 만, 목록 없으면 null·null 만).
#[test]
fn t18_3_agy_validate_takes_listed_base_and_its_efforts_only() {
    let err = |field, example| {
        Err(AppError::new(
            ErrorCode::Format,
            &[("field", field), ("example", example)],
        ))
    };
    let none = ModelChoice {
        model: None,
        effort: None,
    };
    assert_eq!(validate("agy", None, None), Ok(none));
    let model_err = err("model", "L_AI_MODEL_DEFAULT");
    assert_eq!(validate("agy", Some("gemini-4-carbon"), None), model_err);
    read_agy(&CARBON);
    assert_eq!(models("agy"), ["gemini-4-carbon", "gemini-flash"]);
    let carbon = validate("agy", Some("gemini-4-carbon"), Some("high"));
    assert_eq!(carbon, Ok(pick("gemini-4-carbon", Some(Effort::High))));
    let xhigh = validate("agy", Some("gemini-4-carbon"), Some("xhigh"));
    assert_eq!(xhigh, err("effort", "low"));
    let null = validate("agy", Some("gemini-4-carbon"), None);
    assert_eq!(null, err("effort", "low"));
    let flash = validate("agy", Some("gemini-flash"), None);
    assert_eq!(flash, Ok(pick("gemini-flash", None)));
    let flash_low = validate("agy", Some("gemini-flash"), Some("low"));
    assert_eq!(flash_low, err("effort", "null"));
    let raw = validate("agy", Some("gemini-4-carbon-high"), Some("high"));
    assert_eq!(raw, model_err);
}

/// T18.3: 실행 인자 = 원래 CLI id. 그 바탕에 없는 강도는 더 낮은 것 중 가장 높은 값 → 없으면 가장 낮은 값(codex 와 같은 `lowered`).
#[test]
fn t18_3_agy_args_are_original_cli_id_with_lowering() {
    use Effort::*;
    read_agy(&[
        "gemini-4-carbon-low",
        "gemini-4-carbon-medium",
        "gemini-4-carbon-HIGH",
        "gemini-4-upper-high",
        "gemini-4-upper-xhigh",
        "gemini-flash",
    ]);
    let run = |model, effort| strs(args("agy", &pick(model, effort)));
    let carbon_high = ["--model", "gemini-4-carbon-HIGH"];
    assert_eq!(run("gemini-4-carbon", Some(High)), carbon_high);
    assert_eq!(run("gemini-4-carbon", Some(Xhigh)), carbon_high);
    assert_eq!(run("gemini-4-carbon", Some(Max)), carbon_high);
    let medium = ["--model", "gemini-4-carbon-medium"];
    assert_eq!(run("gemini-4-carbon", Some(Medium)), medium);
    let upper_high = ["--model", "gemini-4-upper-high"];
    assert_eq!(run("gemini-4-upper", Some(Low)), upper_high);
    assert_eq!(run("gemini-4-upper", Some(Medium)), upper_high);
    let flash = ["--model", "gemini-flash"];
    assert_eq!(run("gemini-flash", None), flash);
    assert_eq!(run("gemini-flash", Some(Low)), flash);
    assert!(run("gemini-gone", Some(Low)).is_empty());
    assert_eq!(lowered(&[Low, Medium, High], Xhigh), High);
    assert_eq!(lowered(&[High, Xhigh], Low), High);
}

/// T18.3: 기본 = 바탕 `gemini-4-hydrogen`·보통. 그 바탕이 없으면 첫 바탕 + 보통(맞지 않으면 낮춤), 강도 없는 바탕은 null.
#[test]
fn t18_3_agy_default_is_hydrogen_medium_or_first_base_lowered() {
    use Effort::*;
    read_agy(&[
        "gemini-4-neon-low",
        "gemini-4-hydrogen-low",
        "gemini-4-hydrogen-medium",
        "gemini-4-hydrogen-high",
    ]);
    let hydrogen = pick("gemini-4-hydrogen", Some(Medium));
    assert_eq!(normalize("agy", None, None), hydrogen);
    assert_eq!(normalize("agy", Some("gone"), Some("ultra")), hydrogen);
    let want = ["--model", "gemini-4-hydrogen-medium"];
    assert_eq!(strs(args("agy", &hydrogen)), want);
    let neon = normalize("agy", Some("gemini-4-neon"), Some("high"));
    assert_eq!(neon, pick("gemini-4-neon", Some(Low)));
    assert!(!cli_default("agy"));
    read_agy(&[
        "gemini-4-carbon-high",
        "gemini-4-carbon-xhigh",
        "gemini-4-neon-medium",
    ]);
    let first = normalize("agy", None, None);
    assert_eq!(first, pick("gemini-4-carbon", Some(High)));
    read_agy(&["gemini-flash", "gemini-4-carbon-low"]);
    assert_eq!(normalize("agy", None, None), pick("gemini-flash", None));
}

/// T18.6: agy 목록이 있으면 저장·요청 경계의 모델 null 은 E_FORMAT(claude 와 같은 꼴, example = 기본 바탕, 없으면 첫
/// 바탕 — 메인 결정 2026-12-17), 목록이 없으면 null·null 그대로 성공. 읽기 경계 normalize 는 기본 바탕 그대로.
#[test]
fn t18_6_agy_validate_rejects_null_model_when_listed() {
    let err = |example| {
        let params = [("field", "model"), ("example", example)];
        Err(AppError::new(ErrorCode::Format, &params))
    };
    let none = ModelChoice {
        model: None,
        effort: None,
    };
    read_agy(&[]);
    assert_eq!(validate("agy", None, None), Ok(none));
    read_agy(&["gemini-4-neon-low", "gemini-4-hydrogen-medium"]);
    assert_eq!(validate("agy", None, None), err("gemini-4-hydrogen"));
    assert_eq!(
        validate("agy", None, Some("medium")),
        err("gemini-4-hydrogen")
    );
    let hydrogen = pick("gemini-4-hydrogen", Some(Effort::Medium));
    assert_eq!(normalize("agy", None, None), hydrogen);
    read_agy(&["gemini-4-neon-low", "gemini-4-neon-high"]);
    assert_eq!(validate("agy", None, None), err("gemini-4-neon"));
}

/// T18.4: 옛 저장값 원래 CLI id `<바탕>-<강도>` 는 바탕 + 그 강도(없으면 낮춤), 강도 null 은 기본 강도,
/// 목록 밖 바탕은 기본, 빈 목록이면 null·null. codex id 는 나누지 않는다.
#[test]
fn t18_4_agy_old_saved_cli_id_reads_as_base_and_effort() {
    use Effort::*;
    read_agy(&[
        "gemini-4-carbon-low",
        "gemini-4-carbon-medium",
        "gemini-4-carbon-high",
        "gemini-4-hydrogen-medium",
        "gemini-flash",
    ]);
    let n = |m, e| normalize("agy", Some(m), e);
    let carbon = |e| pick("gemini-4-carbon", Some(e));
    assert_eq!(n("gemini-4-carbon-high", None), carbon(High));
    assert_eq!(n("gemini-4-carbon-HIGH", Some("low")), carbon(High));
    assert_eq!(n("gemini-4-carbon-xhigh", None), carbon(High));
    assert_eq!(n("gemini-4-carbon", None), carbon(Medium));
    assert_eq!(n("gemini-4-carbon", Some("low")), carbon(Low));
    assert_eq!(n("gemini-flash-high", None), pick("gemini-flash", None));
    let hydrogen = pick("gemini-4-hydrogen", Some(Medium));
    assert_eq!(n("gemini-4-gone-high", None), hydrogen);
    let luna = normalize("codex", Some("gpt-6-luna-high"), None);
    assert_eq!(luna, pick("gpt-6-luna", Some(Medium)));
    read_agy(&[]);
    let none = ModelChoice {
        model: None,
        effort: None,
    };
    assert_eq!(n("gemini-4-carbon-high", None), none);
    assert_eq!(n("gemini-4-carbon", Some("high")), none);
}
