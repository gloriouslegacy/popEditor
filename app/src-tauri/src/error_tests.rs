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
    let catalog = catalog();
    assert!(!catalog.is_empty());
    for (key, text) in catalog {
        assert!(!text.trim().is_empty(), "{key}: empty text");
        assert!(!text.contains(['<', '>']), "{key}: <…> -> {{name}}");
        assert_eq!(text.matches('{').count(), text.matches('}').count());
        for name in placeholders(text) {
            let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase());
            assert!(ok, "{key}: bad placeholder {{{name}}}");
        }
    }
}

#[test]
fn every_rust_code_has_catalog_text() {
    let missing: Vec<&str> = ErrorCode::ALL
        .iter()
        .map(|c| c.as_str())
        .filter(|c| !catalog().contains_key(*c))
        .collect();
    assert!(missing.is_empty(), "not in messages.ko.json: {missing:?}");
}

#[test]
fn declared_params_match_catalog_placeholders() {
    for code in ErrorCode::ALL {
        let declared: BTreeSet<&str> = code.params().iter().copied().collect();
        let text = &catalog()[code.as_str()];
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
