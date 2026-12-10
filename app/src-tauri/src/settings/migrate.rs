// settings::migrate: formatVersion 1 → 2 이전(design/connect.md V-3, spec F12 D5). 파일 I/O 없음.
// 결과는 v2 모양 값이고, 칸 정규화(모르는 id·중복·빠진 구독)는 v2 읽기가 한다.
use serde_json::{json, Map, Value};

/// v1 에서 그대로 옮기는 모델 칸(CLI 구독). 키 연결 모델은 옮기지 않고 기본값(메인 결정 2026-12-10 M4).
const KEPT_MODELS: [&str; 3] = ["claude", "codex", "agy"];
/// 로그에 남기는 사용자 id 앞 글자 수.
const LOG_ID_CHARS: usize = 32;

/// (v2 값, auth 값이 `account`·`apiKey` 밖이던 제공자 id — 로그용 앞 32자).
/// order 에 chatgpt 를 claude 바로 뒤에(없으면 맨 앞) 끼우고, auth 는 모두 버리고, CLI 모델만 옮긴다.
/// 모르는 auth 값도 그 제공자 칸만 버린다(파일 전체를 손상으로 보지 않음, 호출자가 WARN).
pub(super) fn v1_to_v2(v1: &Value) -> (Value, Vec<String>) {
    let ai = &v1["ai"];
    let mut order: Vec<Value> = (ai["order"].as_array().into_iter().flatten())
        .filter(|v| v.is_string())
        .cloned()
        .collect();
    let claude = order.iter().position(|v| v == "claude");
    order.insert(claude.map_or(0, |i| i + 1), json!("chatgpt"));
    let unknown = (ai["auth"].as_object().into_iter().flatten())
        .filter(|(_, mode)| *mode != "account" && *mode != "apiKey")
        .map(|(id, _)| id.chars().take(LOG_ID_CHARS).collect())
        .collect();
    let models: Map<String, Value> = (ai["models"].as_object().into_iter().flatten())
        .filter(|(id, _)| KEPT_MODELS.contains(&id.as_str()))
        .map(|(id, m)| (id.clone(), m.clone()))
        .collect();
    let v2 = json!({ "formatVersion": 2, "ai": { "order": order, "models": models } });
    (v2, unknown)
}
