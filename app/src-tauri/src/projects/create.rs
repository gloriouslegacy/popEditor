// projects 생성 규칙: 요청 사전 검사·시안이 쓰는 프리셋 로고 키·이름 기본값(명세 F10, s4-review §4 S1).
// 명령 경계(`projects_create`·`blocking`)는 commands, 파일 일은 store.
use popeditor_core::migrate::Format;
use popeditor_core::{
    validate_file_safe_name, AssetInfo, Design, ElementKind, Preset, ProjectMeta,
};
use serde::Deserialize;

use super::commands::{check_design, check_preset, format_error};
use super::store::ProjectStore;
use crate::error::{text_in, AppError, ErrorCode, Lang};
use crate::storage::AssetKey;

/// 이름 기본값 = 프롬프트 앞 20자, 쓸 수 없으면 `L_DEFAULT_PROJECT` 의 화면 언어 문구.
const DEFAULT_NAME_CHARS: usize = 20;
/// 첨부 파일 이름·MIME·templateId·provider 의 사전 검사 상한(char).
const FIELD_MAX_CHARS: usize = 255;

/// 프로젝트 생성 요청(시안 카드 선택 → 화면이 jobs 결과·프리셋에서 모아 보냄). 백엔드가 core 로 다시 검증한다.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateRequest {
    /// 시안을 만든 프리셋(복사본으로 저장, id = presetSourceId).
    preset: Preset,
    design: Design,
    /// 첨부 순서대로. 키는 tmp 자산 키.
    #[serde(default)]
    pub(super) attachments: Vec<Attachment>,
    template_id: Option<String>,
    provider: Option<String>,
    /// 이름 기본값의 원천.
    prompt: String,
}

/// 첨부 하나: tmp 자산 키 + 원래 파일 정보(`{key, name, mime, w, h}`).
#[derive(Deserialize)]
pub(crate) struct Attachment {
    key: String,
    #[serde(flatten)]
    info: AssetInfo,
}

/// 검사 순서: 화면 언어(`ko`·`en`, 밖이면 E_FORMAT language) → 프롬프트 길이·첨부 개수·키·글자 수 → 프리셋 → 시안(canvas == 프리셋 포함) → 이미지 src 가 첨부 또는
/// 프리셋 로고 → 저장(첨부 tmp·로고 presets/assets 복사 → design.json → project.json → 폴더 rename). 어긋나면 폴더를 만들지 않는다.
pub(super) fn create(
    store: &ProjectStore,
    req: CreateRequest,
    language: &str,
    now: &str,
) -> Result<ProjectMeta, AppError> {
    let lang = Lang::from_arg(language)?;
    let attachments = precheck(&req)?;
    let logos = logo_keys(&req, &attachments)?;
    let meta = ProjectMeta {
        v: ProjectMeta::STEPS.len() as u32 + 1,
        id: String::new(), // store 가 새 id 를 붙인다
        name: default_name(&req.prompt, lang),
        created_at: now.to_owned(),
        updated_at: now.to_owned(),
        preset_source_id: req.preset.id.clone(),
        preset: req.preset,
        template_id: req.template_id,
        last_provider: req.provider,
        attachments: req.attachments.iter().map(|a| a.key.clone()).collect(),
        // shortcut: 로고는 assets/ 로 복사하지만 원래 파일 정보가 요청에 없어 assets 맵에 넣지 않는다, 로고 정보 원천이 정해지면 추가.
        assets: req
            .attachments
            .into_iter()
            .map(|a| (a.key, a.info))
            .collect(),
    };
    store.create(meta, &req.design, &attachments, &logos)
}

/// 개수·길이 사전 검사. 통과하면 첨부 자산 키(순서대로, 중복 없음).
fn precheck(req: &CreateRequest) -> Result<Vec<AssetKey>, AppError> {
    let max = popeditor_core::limits::get().prompt_max_chars;
    if req.prompt.chars().count() > max {
        let max = max.to_string();
        let params = [("field", "prompt"), ("min", "0"), ("max", &*max)];
        return Err(AppError::new(ErrorCode::Range, &params));
    }
    let n = popeditor_core::limits::get().attachments_max;
    if req.attachments.len() > n {
        let n = n.to_string();
        let params = [("field", "attachments"), ("n", &*n)];
        return Err(AppError::new(ErrorCode::TooMany, &params));
    }
    let mut keys: Vec<AssetKey> = Vec::new();
    for a in &req.attachments {
        let long = [&a.info.name, &a.info.mime].iter().any(|s| too_long(s));
        match AssetKey::parse(&a.key) {
            Some(k) if !long && !keys.contains(&k) => keys.push(k),
            _ => {
                let cause = "attachment key format, duplicate key or long name/mime";
                return Err(format_error("attachments", "<sha256>.png").with_cause(cause));
            }
        }
    }
    let optional = [
        ("templateId", "builtin-sale-portrait", &req.template_id),
        ("provider", "claude", &req.provider),
    ];
    if let Some((field, example, _)) = optional
        .iter()
        .find(|(.., v)| v.as_deref().is_some_and(too_long))
    {
        return Err(format_error(field, example).with_cause("too long"));
    }
    Ok(keys)
}

/// 프리셋·시안 검사 뒤 presets/assets 에서 복사할 키: 시안이 쓰는 프리셋 로고(첨부와 같은 키는 첨부로 복사).
/// 그 밖의 이미지 src = E_FORMAT(design).
fn logo_keys(req: &CreateRequest, attachments: &[AssetKey]) -> Result<Vec<AssetKey>, AppError> {
    check_preset(&req.preset)?;
    check_design(&req.design, &req.preset)?;
    let srcs = req.design.elements.iter().filter_map(|e| match &e.kind {
        ElementKind::Image(i) => i.src.as_deref(),
        _ => None,
    });
    let mut keys: Vec<AssetKey> = Vec::new();
    for src in srcs {
        if attachments.iter().chain(&keys).any(|k| k.as_str() == src) {
            continue;
        }
        if !req.preset.brand.logos.iter().any(|l| l == src) {
            let cause = format!(
                "image src is neither attachment nor preset logo key={}",
                &src[..12]
            );
            return Err(format_error("L_FIELD_DESIGN", "Design").with_cause(cause));
        }
        keys.push(AssetKey::parse(src).expect("validate_design checked src key format"));
    }
    Ok(keys)
}

/// 프롬프트 앞 20자(trim, 파일명에 못 쓰는 글자는 `_`). 비거나 그래도 쓸 수 없으면(예약 이름·끝 점) 만든 때 화면 언어의
/// `L_DEFAULT_PROJECT`(F14 저장 기본 글, 나중에 언어를 바꿔도 그대로).
pub(super) fn default_name(prompt: &str, lang: Lang) -> String {
    let unsafe_char = |c: char| {
        let one = c.encode_utf8(&mut [0; 4]).to_owned();
        !matches!(c, '.' | ' ') && !validate_file_safe_name("name", &one).is_empty()
    };
    let head = prompt.trim().chars().take(DEFAULT_NAME_CHARS);
    let name: String = head.map(|c| if unsafe_char(c) { '_' } else { c }).collect();
    let name = name.trim();
    if name.is_empty() || !validate_file_safe_name("name", name).is_empty() {
        return text_in(lang, "L_DEFAULT_PROJECT").to_owned();
    }
    name.to_owned()
}

fn too_long(s: &str) -> bool {
    s.chars().count() > FIELD_MAX_CHARS
}
