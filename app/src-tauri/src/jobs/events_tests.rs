// JobEvent::resume_usage 분기(events.rs 의 `mod tests`, spec F13 예외 칸 Codex 401): 401 로 쉬는 연결은
// 시안을 빠짐없이 얻었을 때만 풀린다. 풀렸는지는 다음 조회가 실제로 도는지(조회 횟수)로 본다.
use super::*;
use crate::ai::usage::Failure as UsageFailure;
use crate::error::ErrorCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const NOTE: &str = include_str!("../../../shared/fixtures/design/v1/image-note.json");

fn design() -> Design {
    serde_json::from_str(NOTE).unwrap()
}

fn preset() -> Preset {
    serde_json::from_value(serde_json::json!({
        "v": 1, "id": "0123456789abcdef", "name": "세로", "w": 1080, "h": 1920,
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

fn done(requested: usize, got: usize) -> JobEvent {
    let variant = || Variant {
        design: design(),
        template_id: "t".into(),
        template_name: "t".into(),
        warnings: vec![],
        image_as_text: false,
    };
    JobEvent::Done {
        requested,
        provider: ProviderRef::of("codex"),
        preset: Box::new(preset()),
        designs: (0..got).map(|_| variant()).collect(),
    }
}

fn edited(skipped: usize) -> JobEvent {
    JobEvent::Edited {
        provider: ProviderRef::of("codex"),
        design: design(),
        changes: vec![],
        skipped,
    }
}

/// codex 가 401 로 쉬는 캐시에 `event` 를 보낸 뒤 조회하면 몇 번째 조회까지 돌았는지.
fn fetches_after(event: JobEvent) -> usize {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let fetch = move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(UsageFailure::Unauthorized)
    };
    let usage = UsageCache::fake_source("codex", fetch, chrono::Utc::now);
    usage.get("codex", false);
    usage.get("codex", false);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "rests after 401");
    event.resume_usage(&usage);
    usage.get("codex", false);
    calls.load(Ordering::SeqCst)
}

#[test]
fn t13_done_with_every_design_resumes() {
    assert_eq!(fetches_after(done(3, 3)), 2);
}

#[test]
fn t13_done_with_some_designs_keeps_resting() {
    assert_eq!(fetches_after(done(3, 2)), 1);
}

#[test]
fn t13_edited_without_skips_resumes() {
    assert_eq!(fetches_after(edited(0)), 2);
}

#[test]
fn t13_edited_with_skips_keeps_resting() {
    assert_eq!(fetches_after(edited(1)), 1);
}

#[test]
fn t13_failed_keeps_resting() {
    let failed = JobEvent::Failed {
        error: AppError::new(ErrorCode::Login, &[("provider", "codex")]),
        retry_other: None,
    };
    assert_eq!(fetches_after(failed), 1);
}

#[test]
fn t13_cancelled_keeps_resting() {
    assert_eq!(fetches_after(JobEvent::Cancelled), 1);
}
