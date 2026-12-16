// error 테스트(error.rs 의 `mod tests`).
use super::*;
use std::collections::BTreeSet;

fn placeholders(template: &str) -> BTreeSet<&str> {
    template
        .split('{')
        .skip(1)
        .filter_map(|s| s.split_once('}').map(|(name, _)| name))
        .collect()
}

#[test]
fn catalog_is_flat_map_with_wellformed_texts() {
    for lang in [Lang::Ko, Lang::En] {
        let catalog = catalog(lang);
        assert!(!catalog.is_empty());
        for (key, text) in catalog {
            assert!(!text.trim().is_empty(), "{lang:?} {key}: empty text");
            assert!(
                !text.contains(['<', '>']),
                "{lang:?} {key}: <…> -> {{name}}"
            );
            assert_eq!(text.matches('{').count(), text.matches('}').count());
            for name in placeholders(text) {
                let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase());
                assert!(ok, "{lang:?} {key}: bad placeholder {{{name}}}");
            }
        }
    }
}

#[test]
fn every_rust_code_has_catalog_text() {
    let missing: Vec<&str> = ErrorCode::ALL
        .iter()
        .map(|c| c.as_str())
        .filter(|c| !catalog(Lang::Ko).contains_key(*c))
        .collect();
    assert!(missing.is_empty(), "not in messages.ko.json: {missing:?}");
}

#[test]
fn skill_notice_and_builtin_keys_exist_in_both_catalogs() {
    let builtin = ["COPY_POLISH", "SALE_COPY", "EVENT_NOTICE", "ENGLISH_POLISH"];
    let mut keys: Vec<String> = builtin
        .iter()
        .flat_map(|b| ["TITLE", "DESC"].map(|part| format!("L_SKILL_BUILTIN_{b}_{part}")))
        .collect();
    let notices = [
        "I_SKILL_SAME_NAME",
        "I_SKILL_SKIPPED_FILES",
        "I_SKILL_FIXED",
    ];
    keys.extend(notices.map(String::from));
    for lang in [Lang::Ko, Lang::En] {
        for key in &keys {
            assert!(catalog(lang).contains_key(key), "{lang:?} {key}");
        }
    }
}

#[test]
fn export_notice_and_field_keys_exist_in_both_catalogs() {
    let keys = [
        "W_FONT_FALLBACK",
        "W_FONT_OUTLINED",
        "W_PDF_PAGE_TOO_LARGE",
        "W_SVG_TEXT_FONT",
        "L_FIELD_DPI",
        "L_FIELD_JPG_QUALITY",
    ];
    for lang in [Lang::Ko, Lang::En] {
        for key in keys {
            assert!(catalog(lang).contains_key(key), "{lang:?} {key}");
        }
    }
}

#[test]
fn declared_params_match_catalog_placeholders() {
    for code in ErrorCode::ALL {
        let declared: BTreeSet<&str> = code.params().iter().copied().collect();
        let text = &catalog(Lang::Ko)[code.as_str()];
        assert_eq!(declared, placeholders(text), "{}", code.as_str());
    }
}

#[test]
fn message_fills_every_placeholder() {
    for code in ErrorCode::ALL {
        let params: Vec<(&str, &str)> = code.params().iter().map(|p| (*p, "값")).collect();
        let message = AppError::new(*code, &params).message();
        assert!(!message.contains(['{', '}']), "{code:?}: {message}");
    }
}

#[test]
fn data_dir_message_and_wire_shape() {
    let err = AppError::new(ErrorCode::DataDir, &[("path", r"C:\data")]);
    assert_eq!(err.message(), r"C:\data를 만들 수 없습니다");
    assert_eq!(err.to_string(), r"E_DATA_DIR: C:\data를 만들 수 없습니다");
    let wire = serde_json::to_value(&err).expect("AppError serializes");
    let expected = serde_json::json!({
        "code": "E_DATA_DIR",
        "message": r"C:\data를 만들 수 없습니다",
        "params": { "path": r"C:\data" },
    });
    assert_eq!(wire, expected);
}

#[test]
fn network_and_ai_busy_wire_shape() {
    let network = serde_json::to_value(AppError::new(ErrorCode::Network, &[])).expect("serializes");
    let expected = serde_json::json!({
        "code": "E_NETWORK",
        "message": "AI 서버에 연결할 수 없습니다. 인터넷 연결을 확인하세요",
        "params": {},
    });
    assert_eq!(network, expected);
    let busy = AppError::new(ErrorCode::AiBusy, &[("provider", "OpenRouter")]);
    let expected = serde_json::json!({
        "code": "E_AI_BUSY",
        "message": "OpenRouter AI 서버가 바쁩니다. 잠시 뒤 다시 시도하세요",
        "params": { "provider": "OpenRouter" },
    });
    assert_eq!(serde_json::to_value(&busy).expect("serializes"), expected);
    assert_eq!(busy.level(), log::Level::Error);
}

#[test]
fn render_is_single_pass_and_keeps_unknown_names() {
    let params = BTreeMap::from([
        ("a".to_owned(), "{b}".to_owned()),
        ("b".to_owned(), "x".to_owned()),
    ]);
    assert_eq!(render("{a}-{b}-{c}-{", &params), "{b}-x-{c}-{");
}

#[test]
fn cause_is_not_serialized_or_displayed() {
    let plain = AppError::new(ErrorCode::DataDir, &[("path", r"C:\data")]);
    let caused = plain.clone().with_cause("kind=PermissionDenied os=5");
    assert_eq!(caused.cause(), Some("kind=PermissionDenied os=5"));
    let wire = serde_json::to_value(&caused).expect("AppError serializes");
    assert_eq!(wire, serde_json::to_value(&plain).expect("serializes"));
    assert_eq!(wire.as_object().map(|o| o.len()), Some(3));
    assert_eq!(caused.to_string(), plain.to_string());
}

#[test]
fn default_level_follows_code_table() {
    use ErrorCode::*;
    let rejected = [
        FileType,
        FileSize,
        FileSizeKib,
        FileBroken,
        ImagePixels,
        ReadOnly,
        Required,
        Range,
        TooMany,
        Format,
        DupName,
        Token,
        Filename,
        Cancelled,
        SkillLink,
        SkillNotFound,
        SkillTotal,
        PathTooLong,
        NameTooLong,
    ];
    for code in ErrorCode::ALL {
        let want = if rejected.contains(code) {
            log::Level::Info
        } else {
            log::Level::Error
        };
        assert_eq!(AppError::new(*code, &[]).level(), want, "{code:?}");
    }
}

#[test]
fn fault_raises_rejected_code_to_error() {
    let err = AppError::new(ErrorCode::FileBroken, &[("file", "a.json")]);
    assert_eq!(err.level(), log::Level::Info);
    assert_eq!(err.fault().level(), log::Level::Error);
}

#[test]
fn with_cause_cuts_at_512_chars_and_overwrites() {
    let long = "가".repeat(CAUSE_MAX_CHARS + 88);
    let err = AppError::new(ErrorCode::Save, &[("path", "p")]).with_cause(&long);
    let cause = err.cause().expect("cause set");
    assert_eq!(cause.chars().count(), CAUSE_MAX_CHARS);
    assert!(long.starts_with(cause));
    assert_eq!(err.with_cause("short").cause(), Some("short"));
}

#[test]
fn eq_ignores_cause_and_for_log_shows_it() {
    let a = AppError::new(ErrorCode::Ipc, &[("cmd", "x")]);
    let b = a.clone().with_cause("io");
    assert_eq!(a, b);
    assert_ne!(a, AppError::new(ErrorCode::Ipc, &[("cmd", "y")]));
    let shown = format!("err={:?} cause=\"io\"", a.to_string());
    assert_eq!(b.for_log().to_string(), shown);
    assert!(a.for_log().to_string().ends_with(r#"cause="-""#));
}

#[test]
fn lang_from_tag_uses_ko_prefix_rule() {
    for tag in ["ko", "ko-KR", "ko_KR.UTF-8"] {
        assert_eq!(Lang::from_tag(tag), Lang::Ko, "{tag}");
    }
    for tag in ["en-US", "", "C", "ja_JP", "@#$ ko"] {
        assert_eq!(Lang::from_tag(tag), Lang::En, "{tag:?}");
    }
}

#[test]
fn lang_from_arg_accepts_only_ko_en() {
    assert_eq!(Lang::from_arg("ko"), Ok(Lang::Ko));
    assert_eq!(Lang::from_arg("en"), Ok(Lang::En));
    let want = AppError::new(
        ErrorCode::Format,
        &[("field", "language"), ("example", "ko")],
    );
    for arg in ["", "KO", "ko-KR", "system", "ja"] {
        assert_eq!(Lang::from_arg(arg), Err(want.clone()), "{arg:?}");
    }
}

#[test]
fn text_in_falls_back_to_ko_then_key() {
    assert_eq!(
        text_in(Lang::En, "E_NETWORK"),
        catalog(Lang::En)["E_NETWORK"]
    );
    assert_eq!(text_in(Lang::Ko, "E_NETWORK"), text("E_NETWORK"));
    assert_eq!(text_in(Lang::En, "L_NO_SUCH_KEY"), "L_NO_SUCH_KEY");
    let en = HashMap::from([("A".to_owned(), "en-a".to_owned())]);
    let ko = HashMap::from([
        ("A".to_owned(), "ko-a".to_owned()),
        ("B".to_owned(), "ko-b".to_owned()),
    ]);
    assert_eq!(find([&en, &ko], "A"), Some("en-a"));
    assert_eq!(find([&en, &ko], "B"), Some("ko-b"));
    assert_eq!(find([&en, &ko], "C"), None);
}

#[test]
fn key_params_resolve_in_each_language() {
    let err = AppError::new(ErrorCode::Key, &[("provider", "L_CONN_ANTHROPIC")]);
    let anthropic = |lang| catalog(lang)["L_CONN_ANTHROPIC"].clone();
    for lang in [Lang::Ko, Lang::En] {
        let want = catalog(lang)["E_KEY"].replace("{provider}", &anthropic(lang));
        assert_eq!(err.message_in(lang), want, "{lang:?}");
    }
    assert_eq!(err.message(), err.message_in(Lang::Ko));
    assert!(!err.message().contains("L_CONN"));
    let wire = serde_json::to_value(&err).expect("serializes");
    assert_eq!(wire["params"]["provider"], "L_CONN_ANTHROPIC");
    assert_eq!(wire["message"], err.message());
}

#[test]
fn key_params_fill_once_and_leave_other_values() {
    let params = [
        ("field", "L_FIELD_NAME"),
        ("example", "L_EXAMPLE_CHARS_NO_SPACE"),
        ("max", "L_CONN_ANTHROPIC"),
    ];
    let err = AppError::new(ErrorCode::Format, &params);
    let en = |k: &str| catalog(Lang::En)[k].clone();
    let example = en("L_EXAMPLE_CHARS_NO_SPACE").replace("{max}", "L_CONN_ANTHROPIC");
    let want = en("E_FORMAT")
        .replace("{field}", &en("L_FIELD_NAME"))
        .replace("{example}", &example);
    assert_eq!(err.message_in(Lang::En), want);
    let raw = [
        ("provider", "L_NO_SUCH_KEY"),
        ("detail", "L_CONN_ANTHROPIC x"),
    ];
    let err = AppError::new(ErrorCode::Cli, &raw);
    assert_eq!(err.message(), "L_NO_SUCH_KEY 오류: L_CONN_ANTHROPIC x");
    let not_key_param = AppError::new(ErrorCode::DataDir, &[("path", "L_CONN_ANTHROPIC")]);
    assert!(not_key_param.message().starts_with("L_CONN_ANTHROPIC"));
}
