// jobs real_cli_bench: F5 완료 기준 60초 측정(s4-structure §8, H34). 실제 claude CLI·계정 한도를 쓰므로 `#[ignore]` +
// `POPEDITOR_REAL_CLI=claude` 일 때만 돈다. Tauri 없이 generate 흐름 그대로, 데이터 폴더는 임시 폴더, 키링은 읽지 않는다(계정 로그인만).
use std::sync::{atomic::AtomicBool, Arc};
use std::time::Instant;

use popeditor_core::Preset;
use serde_json::json;

use super::generate::{generate, Attached, Failure, Request};
use super::select::{Providers, AUTO};
use super::Cause;
use crate::ai::keys::KeyState;
use crate::ai::run::ImageExt;
use crate::ai::{self, AuthKind, StatusCache};
use crate::assets::TmpAssets;
use crate::settings::SettingsStore;
use crate::templates::{self, TemplateStore};

const PRODUCT_PNG: &[u8] = include_bytes!("../../tests/fixtures/product.png");
const PROMPT: &str = "봄 시즌 세일 30% 세로형, 꽃 배경";
const ROUNDS: u64 = 5;
const COUNT: usize = 3;

/// spec F5 예시 프리셋 "본관 1F 세로"(1080×1920).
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

#[test]
#[ignore = "실제 claude CLI 와 계정 한도를 쓴다: POPEDITOR_REAL_CLI=claude"]
fn real_cli_bench() {
    if std::env::var("POPEDITOR_REAL_CLI").as_deref() != Ok("claude") {
        return;
    }
    let data = std::env::temp_dir().join(format!("popeditor-bench-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    let tmp = TmpAssets::new(&data);
    let key = tmp.import_for_test("product.png", PRODUCT_PNG).unwrap();
    let (info, source) = tmp.get(&key).unwrap();
    let attachments = [Attached {
        key,
        info,
        source,
        ext: ImageExt::Png,
    }];
    let store = TemplateStore::new(&data);
    let prefs = SettingsStore::load(&data).get();
    let rows = StatusCache::new().refresh();
    let ids = ai::PROVIDERS.iter().map(|p| p.spec().id.to_owned());
    let auth = ids.clone().map(|id| (id, AuthKind::Account)).collect();
    let keys = ids.map(|id| (id, KeyState::Missing)).collect();
    let providers = Providers {
        rows: &rows,
        order: &prefs.order,
        auth: &auth,
        keys: &keys,
    };
    let preset = preset();
    let mut secs = Vec::new();
    for round in 1..=ROUNDS {
        let request = Request {
            preset: &preset,
            templates: templates::candidates(&store).unwrap(),
            chosen: None,
            count: COUNT,
            prompt: PROMPT,
            attachments: &attachments,
            provider: AUTO,
            auth_override: None,
            choices: ai::PROVIDERS
                .iter()
                .map(|p| p.spec().id)
                .map(|id| (id.to_owned(), prefs.choice(id)))
                .collect(),
            choice: None,
            seed: round,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let start = Instant::now();
        let result = generate(request, &providers, &ai::run::run, &mut |_| {});
        let s = start.elapsed().as_secs_f64();
        secs.push(s);
        let (provider, designs, class, stop) = match &result {
            Ok(g) => (g.provider, g.designs.len(), "ok".to_owned(), false),
            Err(Failure::Refused(e)) => ("-", 0, e.to_string(), true),
            Err(Failure::Failed(p, cause, e)) => {
                let stop = matches!(cause, Cause::Timeout | Cause::Limit);
                (*p, 0, e.to_string(), stop)
            }
        };
        let class = class.split(':').next().unwrap_or_default();
        println!("bench round={round} secs={s:.1} designs={designs}/{COUNT} provider={provider} class={class}");
        // 품질 확인용: POPEDITOR_BENCH_OUT(스크래치 폴더)이 있으면 회차마다 시안을 JSON 으로 남긴다.
        if let (Ok(g), Ok(dir)) = (&result, std::env::var("POPEDITOR_BENCH_OUT")) {
            let path = std::path::Path::new(&dir).join(format!("round{round}.json"));
            std::fs::write(path, serde_json::to_vec_pretty(&g.designs).unwrap()).unwrap();
        }
        // 시간 초과·한도 소진·실행 전 거부면 더 돌리지 않는다(계정 한도 보호).
        if stop {
            break;
        }
    }
    std::fs::remove_dir_all(&data).unwrap();
    secs.sort_by(f64::total_cmp);
    let n = secs.len();
    let median = (secs[(n - 1) / 2] + secs[n / 2]) / 2.0;
    println!("bench median_secs={median:.1} runs={n}");
    assert!(median <= 60.0, "F5 median {median:.1}s > 60s");
}
