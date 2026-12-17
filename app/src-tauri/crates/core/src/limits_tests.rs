use super::*;
use serde_json::{Map, Value};

fn keys() -> Map<String, Value> {
    serde_json::from_str(LIMITS_JSON).expect("limits.json is a JSON object")
}

#[test]
fn check_all_passes_for_embedded_file() {
    assert!(check_all().is_ok());
    assert_eq!(get().preset_name_max_chars, 40);
    assert_eq!(get().design_file_max_bytes, 4 << 20);
    assert_eq!(get().chat_file_max_bytes, 4 << 20);
    assert_eq!(get().sse_event_max_bytes, 64 << 10);
    assert_eq!(get().attachment_image_max_pixels, 40_000_000);
    assert_eq!(get().anthropic_image_max_base64_bytes, 10_000_000);
    assert_eq!(get().gemini_request_max_bytes, 20_000_000);
    assert_eq!(get().openai_request_max_bytes, 512_000_000);
    assert_eq!(get().attachment_image_max_edge_px, 2048);
    assert_eq!(get().link_url_max_bytes, 4096);
    assert_eq!(get().cli_login_deadline_secs, 600);
    assert_eq!(get().cli_logout_deadline_secs, 30);
    assert_eq!(get().cli_login_output_max_bytes, 64 << 10);
    assert_eq!(get().cli_login_code_max_chars, 2048);
    assert_eq!(get().cli_login_code_max_writes, 5);
    assert_eq!(get().clipboard_read_timeout_secs, 5);
    assert_eq!(get().usage_cli_deadline_secs, 30);
    assert_eq!(get().usage_http_deadline_secs, 10);
    assert_eq!(get().usage_output_max_bytes, 64 << 10);
    assert_eq!(get().usage_model_name_max_chars, 40);
    assert_eq!(get().usage_windows_max, 16);
    assert_eq!(get().usage_auto_fresh_secs, 300);
    assert_eq!(get().usage_force_gap_secs, 3);
    assert_eq!(get().usage_stale_max_secs, 1800);
    assert_eq!(get().usage_stale_refused_max_secs, 86400);
    assert_eq!(get().usage_retry_min_secs, 30);
    assert_eq!(get().usage_retry_max_secs, 900);
    assert_eq!(get().usage_rate_limit_default_secs, 300);
    assert_eq!(get().usage_rate_limit_max_secs, 3600);
    assert_eq!(get().usage_exit_wait_secs, 3);
    assert_eq!(get().usage_token_file_max_bytes, 64 << 10);
    assert_eq!(get().usage_token_max_chars, 8192);
    assert_eq!(get().usage_account_id_max_chars, 128);
    assert_eq!(get().usage_app_server_deadline_secs, 40);
    assert_eq!(get().model_list_deadline_secs, 10);
    assert_eq!(get().model_list_max_bytes, 1 << 20);
    assert_eq!(get().model_list_max_items, 500);
    assert_eq!(get().open_router_model_list_max_bytes, 4 << 20);
    assert_eq!(get().open_router_model_list_max_items, 2000);
    assert_eq!(get().codex_model_list_max_bytes, 4 << 20);
    assert_eq!(get().models_cache_max_bytes, 1 << 20);
    assert_eq!(get().auth_exchange_deadline_secs, 15);
    assert_eq!(get().auth_exchange_max_bytes, 64 << 10);
    assert_eq!(get().skill_body_max_bytes, 64 << 10);
    assert_eq!(get().skills_request_max_bytes, 128 << 10);
    assert_eq!(get().skill_frontmatter_max_bytes, 64 << 10);
    assert_eq!(get().skills_mine_max, 200);
    assert_eq!(get().skill_name_max_chars, 64);
    assert_eq!(get().skill_title_max_chars, 60);
    assert_eq!(get().skill_description_max_chars, 200);
    assert_eq!(get().skill_folder_scan_max_entries, 5000);
    assert_eq!(get().skill_zip_max_bytes, 52_428_800);
    assert_eq!(get().skill_zip_max_entries, 20_000);
    assert_eq!(get().skill_paste_max_bytes, 2 << 20);
    assert_eq!(get().skill_download_max_bytes, 1 << 20);
    assert_eq!(get().skill_download_deadline_secs, 30);
    assert_eq!(get().jpg_quality_min, 50);
    assert_eq!(get().jpg_quality_max, 100);
    assert_eq!(get().jpg_quality_default, 90);
    assert_eq!(get().print_image_max_px, 8192);
    assert_eq!(get().export_images_max_pixels, 200_000_000);
    assert_eq!(get().pc_font_files_max, 10_000);
    assert_eq!(get().ttc_faces_max, 64);
    assert_eq!(get().pc_font_dir_depth_max, 8);
    assert_eq!(get().font_file_max_bytes, 30 << 20);
    assert_eq!(get().notices_max_bytes, 4 << 20);
}

#[test]
fn attachment_pixels_above_export_total_is_error() {
    let mut m = keys();
    m.insert("exportImagesMaxPixels".into(), Value::from(39_999_999));
    let err = parse(&Value::Object(m).to_string()).expect_err("relation");
    assert!(err.to_string().contains("exportImagesMaxPixels"), "{err}");
}

#[test]
fn jpg_quality_order_is_checked() {
    for (key, value) in [
        ("jpgQualityMin", 91),
        ("jpgQualityDefault", 49),
        ("jpgQualityMax", 101),
    ] {
        let mut m = keys();
        m.insert(key.into(), Value::from(value));
        let err = parse(&Value::Object(m).to_string()).expect_err(key);
        assert!(err.to_string().contains("jpgQuality"), "{key}: {err}");
    }
}

#[test]
fn skill_byte_relations_are_errors() {
    for (key, value) in [
        ("skillsRequestMaxBytes", 256 << 10),
        ("skillBodyMaxBytes", (128 << 10) + 1),
    ] {
        let mut m = keys();
        m.insert(key.into(), Value::from(value));
        let err = parse(&Value::Object(m).to_string()).expect_err(key);
        assert!(err.to_string().contains(key), "{key}: {err}");
    }
}

/// JSON 의 키마다 하나씩 빼면 오류 — 파일의 키 ⊆ 필수 필드. 위 테스트(필드 ⊆ 파일)와 합쳐 둘이 같다.
#[test]
fn every_missing_key_is_an_error_not_a_panic() {
    let all = keys();
    assert!(!all.is_empty());
    for key in all.keys() {
        let mut m = all.clone();
        m.remove(key);
        let err = parse(&Value::Object(m).to_string()).expect_err(key);
        assert!(err.to_string().contains(key.as_str()), "{key}: {err}");
    }
}

#[test]
fn wrong_type_is_an_error() {
    let mut m = keys();
    m.insert("gridMax".into(), Value::from(-1));
    assert!(parse(&Value::Object(m).to_string()).is_err());
}
