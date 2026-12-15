use super::*;
use crate::jobs::edit_prompt::{self, EditPromptInput};

const TEMPLATE: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const NOTE: &str = include_str!("../../../shared/fixtures/design/v1/image-note.json");

/// 1080×1920, 안전 여백 위 100·아래 50·왼쪽 40·오른쪽 20, 로고 1개(고정 위치 없음)·필수 문구 1개.
fn preset() -> Preset {
    serde_json::from_value(json!({
        "v": 1, "id": "0123456789abcdef", "name": "본관 1F 세로", "w": 1080, "h": 1920,
        "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
        "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
        "brand": { "logos": [format!("{}.png", "b".repeat(64))], "colors": ["#E60012"],
            "titleFont": { "family": "Noto Serif KR", "weight": 900 },
            "bodyFont": { "family": "Pretendard", "weight": 400 },
            "requiredTexts": ["문의 1588-0000"], "requiredTextPlacement": "besideLogo" },
        "safeMargin": { "top": 100, "bottom": 50, "left": 40, "right": 20 },
        "logoAnchor": "none"
    }))
    .unwrap()
}

/// 시안 2개(같은 템플릿)·사진 첨부 1개·CLI 전달.
fn generate_doc() -> String {
    let design: Design = serde_json::from_str(TEMPLATE).unwrap();
    let info = AssetInfo {
        name: "상품.png".into(),
        mime: "image/png".into(),
        w: 800,
        h: 600,
    };
    build(&PromptInput {
        preset: &preset(),
        templates: &[("0000000000000001", &design), ("0000000000000001", &design)],
        attachments: &[(ImageExt::Png, &info)],
        delivery: Delivery::Files,
        prompt: "봄 세일 포스터, 따뜻한 분위기",
        skills: &[],
        seed: 0,
    })
    .unwrap()
}

/// 첨부 없음(수정 문서는 이미지를 설명으로만 알린다)·선택 요소 있음.
fn edit_doc() -> String {
    let design: Design = serde_json::from_str(NOTE).unwrap();
    edit_prompt::build(&EditPromptInput {
        preset: &preset(),
        design: &design,
        selected: Some(&design.elements[0].id),
        message: "제목을 더 크게",
        skills: &[],
        seed: 0,
    })
    .unwrap()
}

/// 고정 문서. Windows 체크아웃이 줄바꿈을 CRLF 로 바꿔도 비교가 같도록 LF 로 되돌린다(문서에는 CR 이 없다).
fn fixture(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// 넣을 스킬이 없으면 생성 요청 문서는 스킬 구역 도입 전과 바이트 단위로 같다(F15 불변, T15.6).
#[test]
fn t15_6_generate_doc_without_skills_matches_fixture() {
    let want = fixture(include_str!("../../tests/fixtures/prompt/generate.txt"));
    assert_eq!(generate_doc(), want);
}

/// 수정 요청 문서도 같다(F15 불변, T15.6).
#[test]
fn t15_6_edit_doc_without_skills_matches_fixture() {
    let want = fixture(include_str!("../../tests/fixtures/prompt/edit.txt"));
    assert_eq!(edit_doc(), want);
}
