// presets: 프리셋 목록·조회·저장·복제·삭제·검사 명령과 crate 안 `load`(명세 F3, design-format F3).
// core 검증 결과(Invalid·Warning)를 E_ 코드·경고 키로 바꾸는 곳은 여기(명령 경계)뿐이다.
mod id;
mod input;
mod logos;
mod store;

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Instant;

use log::Level;
use popeditor_core::filename::{self, FileNameCtx};
use popeditor_core::migrate::Format;
use popeditor_core::{
    normalize_preset, preset_warnings, validate_preset, Invalid, InvalidKind, OutputFormat, Preset,
    Warning,
};
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::error::{AppError, ErrorCode};
pub(crate) use logos::*; // presets_add_logo(+ tauri 명령 매크로)·cleanup_logos
pub(crate) use store::PresetStore;

/// 수치 한계 단일 원천(E_RANGE·E_TOO_MANY 의 params 용). 화면·core 도 같은 파일을 읽는다.
const LIMITS_JSON: &str = include_str!("../../../shared/limits.json");
/// E_RANGE params 의 limits.json 키(min, max). 안전 여백은 변 길이에서 계산한다.
const RANGE_KEYS: &[(&str, (&str, &str))] = &[
    ("name", ("presetNameMinChars", "presetNameMaxChars")),
    ("w", ("presetSizeMinPx", "presetSizeMaxPx")),
    ("h", ("presetSizeMinPx", "presetSizeMaxPx")),
    ("grid.cols", ("gridMin", "gridMax")),
    ("grid.rows", ("gridMin", "gridMax")),
    ("dpi", ("dpiMin", "dpiMax")),
    (
        "fileNamePattern",
        ("fileNamePatternMinChars", "fileNamePatternMaxChars"),
    ),
    (
        "brand.requiredTexts",
        ("requiredTextMinChars", "requiredTextMaxChars"),
    ),
];
/// E_TOO_MANY params `n` 의 limits.json 키.
const TOO_MANY_KEYS: &[(&str, &str)] = &[
    ("brand.logos", "brandLogosMax"),
    ("brand.colors", "brandColorsMax"),
    ("brand.requiredTexts", "requiredTextsMax"),
];
/// 경고 키(문구는 화면 카탈로그). params 는 문자열 맵.
const W_TILE_UNEVEN: &str = "W_TILE_UNEVEN";
const W_PDF_PAGE_TOO_LARGE: &str = "W_PDF_PAGE_TOO_LARGE";
/// 파일명 예시의 `{project}` 값(명세 F3 예시).
const EXAMPLE_PROJECT: &str = "봄세일";

/// 목록 한 줄. 방향은 저장하지 않고 w·h 로 계산(landscape | portrait | square).
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PresetSummary {
    id: String,
    name: String,
    w: u32,
    h: u32,
    orientation: &'static str,
}

/// 저장은 허용하는 경고 하나.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct WarningDto {
    code: &'static str,
    params: BTreeMap<&'static str, String>,
}

/// 저장·복제 결과: 저장된 프리셋 + 경고.
#[derive(Debug, Serialize)]
pub(crate) struct Saved {
    preset: Preset,
    warnings: Vec<WarningDto>,
}

/// 검사 결과: 오류 전부(AppError 와이어 형태), 경고, 파일명 예시(만들 수 없으면 null).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Checked {
    errors: Vec<AppError>,
    warnings: Vec<WarningDto>,
    file_name_example: Option<String>,
}

/// 프리셋 목록(이름순, 같은 이름은 id 순). 손상 파일은 빠진다.
#[tauri::command]
pub(crate) fn presets_list(store: State<'_, PresetStore>) -> Result<Vec<PresetSummary>, AppError> {
    let call = Call::start("list", String::new());
    let result = store::list(&store);
    call.finish(Level::Debug, result, |v| format!("count={}", v.len()))
}

/// 프리셋 하나. 형식 밖 id·없는 id = null.
#[tauri::command]
pub(crate) fn presets_get(
    store: State<'_, PresetStore>,
    id: String,
) -> Result<Option<Preset>, AppError> {
    let call = Call::start("get", format!("id={:?}", id6(&id)));
    let result = load(&store, &id);
    call.finish(Level::Debug, result, |p| format!("found={}", p.is_some()))
}

/// 저장. id 없음·null·"" = 새 프리셋(새 id), 형식 맞는 id 이고 파일이 있으면 수정. 첫 오류 하나로 거부.
#[tauri::command]
pub(crate) fn presets_save(
    store: State<'_, PresetStore>,
    preset: Value,
) -> Result<Saved, AppError> {
    let name = preset.get("name").and_then(Value::as_str);
    let call = Call::start("save", format!("name={:?}", name.unwrap_or_default()));
    let result = parse(preset).and_then(|(id, p)| store::save(&store, id, p));
    call.finish(Level::Info, result, |s| {
        format!("id={:?} warnings={}", id6(&s.preset.id), s.warnings.len())
    })
}

/// 복제(이름 뒤 " 복사본", 겹치면 " 복사본 2"…, 새 id). 원본이 없으면 null.
#[tauri::command]
pub(crate) fn presets_duplicate(
    store: State<'_, PresetStore>,
    id: String,
) -> Result<Option<Saved>, AppError> {
    let call = Call::start("duplicate", format!("source={:?}", id6(&id)));
    let result = store::duplicate(&store, &id);
    call.finish(Level::Info, result, |s| match s {
        Some(s) => format!("id={:?} name={:?}", id6(&s.preset.id), s.preset.name),
        None => "found=false".to_owned(),
    })
}

/// 삭제. 없는 id·형식 밖 id 도 성공(멱등). 로고 정리는 E8b.
#[tauri::command]
pub(crate) fn presets_delete(store: State<'_, PresetStore>, id: String) -> Result<(), AppError> {
    let call = Call::start("delete", format!("id={:?}", id6(&id)));
    let result = store::delete(&store, &id);
    call.finish(Level::Info, result, |found| format!("found={found}"))
        .map(drop)
}

/// 저장 전 검사: 오류 전부·경고·파일명 예시(`{project}`=봄세일, n=1, 오늘 날짜). 파일은 쓰지 않는다.
#[tauri::command]
pub(crate) fn presets_validate(
    store: State<'_, PresetStore>,
    preset: Value,
) -> Result<Checked, AppError> {
    let call = Call::start("validate", String::new());
    let today = chrono::Local::now().format("%Y%m%d").to_string();
    let result = validate(&store, preset, &today);
    call.finish(Level::Debug, result, |c| {
        format!("errors={} warnings={}", c.errors.len(), c.warnings.len())
    })
}

/// 프리셋 하나(projects·jobs 용). 형식 밖 id·없는 파일 = None, 손상 = E_FILE_BROKEN.
pub(crate) fn load(store: &PresetStore, id: &str) -> Result<Option<Preset>, AppError> {
    if !store::is_valid_id(id) {
        return Ok(None);
    }
    store.read(id)
}

/// 명령 한 번의 로그 맥락(`presets:` target): 동작·맥락(id 앞 6자·이름)·시작 시각.
struct Call {
    op: &'static str,
    ctx: String,
    started: Instant,
}

impl Call {
    fn start(op: &'static str, ctx: String) -> Self {
        let started = Instant::now();
        Self { op, ctx, started }
    }

    /// 결과 한 줄: 결과·맥락·ms.
    fn finish<T>(
        self,
        level: Level,
        result: Result<T, AppError>,
        ok: impl FnOnce(&T) -> String,
    ) -> Result<T, AppError> {
        let (op, ctx, ms) = (self.op, self.ctx, self.started.elapsed().as_millis());
        match &result {
            Ok(v) => log::log!(target: "presets", level, "{op} result=ok {ctx} {} ms={ms}", ok(v)),
            Err(e) => {
                let e = e.to_string();
                log::log!(target: "presets", level, "{op} result=rejected {ctx} err={e:?} ms={ms}")
            }
        }
        result
    }
}

/// 로그용 id 앞 6자.
fn id6(id: &str) -> String {
    id.chars().take(6).collect()
}

fn validate(store: &PresetStore, input: Value, date: &str) -> Result<Checked, AppError> {
    let (id, mut p) = parse(input)?;
    p.id = id.unwrap_or_default();
    normalize_preset(&mut p);
    let mut errors: Vec<AppError> = validate_preset(&p)
        .iter()
        .map(|invalid| to_app_error(invalid, &p))
        .collect();
    if let Err(invalid) = store::check_unique(&store.all()?, &p) {
        errors.push(to_app_error(&invalid, &p));
    }
    let ctx = FileNameCtx {
        project: EXAMPLE_PROJECT,
        preset: &p.name,
        date,
        n: 1,
    };
    let file_name_example = match filename::render(&p.file_name_pattern, &ctx) {
        Ok(name) => Some(match p.outputs.first() {
            Some(out) => format!("{name}.{}", ext(*out)),
            None => name,
        }),
        Err(kind) => {
            let field = "fileNamePattern";
            let e = to_app_error(&Invalid { field, kind }, &p);
            if !errors.contains(&e) {
                errors.push(e);
            }
            None
        }
    };
    Ok(Checked {
        errors,
        warnings: warnings(&p),
        file_name_example,
    })
}

/// 화면 입력 → (화면이 준 id, Preset). `v` 는 현재 형식으로 채우고 `id` 는 비워 둔다(호출자가 정함).
/// 개수·문자열 크기 상한을 먼저 본다(input::check). id 가 문자열이 아니거나 소문자 16 hex 가 아니면,
/// 또는 Preset 모양이 아니면 E_FORMAT.
fn parse(mut input: Value) -> Result<(Option<String>, Preset), AppError> {
    input::check(&input)?;
    let Some(obj) = input.as_object_mut() else {
        return Err(format_error("preset", "Preset"));
    };
    let id = match obj.remove("id") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(Value::String(s)) if store::is_valid_id(&s) => Some(s),
        Some(_) => return Err(format_error("id", "0123456789abcdef")),
    };
    obj.insert("v".into(), (Preset::STEPS.len() + 1).into());
    obj.insert("id".into(), Value::String(String::new()));
    let p = serde_json::from_value(input).map_err(|e| {
        let e = input::clip(&format!("{e:?}"));
        log::warn!(target: "presets", "preset input not in Preset shape err={e}");
        format_error("preset", "Preset")
    })?;
    Ok((id, p))
}

fn format_error(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

/// core 검증 실패 → AppError. params `field` = JSON 경로(camelCase, 화면이 칸을 찾는 데 씀).
fn to_app_error(invalid: &Invalid, p: &Preset) -> AppError {
    let field = invalid.field;
    let f = ("field", field);
    match &invalid.kind {
        InvalidKind::Required => AppError::new(ErrorCode::Required, &[f]),
        InvalidKind::Range => {
            let (min, max) = range(field, p);
            AppError::new(ErrorCode::Range, &[f, ("min", &min), ("max", &max)])
        }
        InvalidKind::TooMany => input::too_many(field),
        InvalidKind::Format => {
            let example = if field == "brand.colors" {
                "#RRGGBB"
            } else {
                "sha256.png"
            };
            format_error(field, example)
        }
        InvalidKind::Token { name } => {
            let token = format!("{{{}}}", input::clean_token(name));
            AppError::new(ErrorCode::Token, &[f, ("token", &token)])
        }
        InvalidKind::Filename => AppError::new(ErrorCode::Filename, &[f]),
        InvalidKind::DupName => AppError::new(ErrorCode::DupName, &[f]),
    }
}

/// E_RANGE 의 (min, max). 안전 여백은 0 ~ 변 길이 × 상한 % (내림).
fn range(field: &str, p: &Preset) -> (String, String) {
    let side = match field {
        "safeMargin.top" | "safeMargin.bottom" => Some(p.h),
        "safeMargin.left" | "safeMargin.right" => Some(p.w),
        _ => None,
    };
    if let Some(side) = side {
        let pct = limits()["safeMarginMaxPercentOfSide"]
            .as_u64()
            .expect("limits.json safeMarginMaxPercentOfSide is a number");
        return ("0".to_owned(), (u64::from(side) * pct / 100).to_string());
    }
    input::key_range(field)
}

fn limits() -> &'static Value {
    static LIMITS: OnceLock<Value> = OnceLock::new();
    LIMITS.get_or_init(|| serde_json::from_str(LIMITS_JSON).expect("embedded limits.json parses"))
}

fn limit(key: &str) -> String {
    limits()[key].to_string()
}

fn ext(out: OutputFormat) -> &'static str {
    match out {
        OutputFormat::Png => "png",
        OutputFormat::Jpg => "jpg",
        OutputFormat::Pdf => "pdf",
        OutputFormat::Ai => "ai",
    }
}

/// 경고(F3): 너비·높이가 분할로 안 나눠짐, PDF·ai 페이지 상한 초과(최소 DPI, core).
fn warnings(p: &Preset) -> Vec<WarningDto> {
    // shortcut: 타일 고르지 않음 판정은 core Warning 에 없어 여기서 한다 — core 를 고칠 때 preset_warnings 로 옮긴다.
    let uneven = |side: u32, n: u32| side.checked_rem(n).is_some_and(|r| r != 0);
    let tile = (uneven(p.w, p.grid.cols) || uneven(p.h, p.grid.rows)).then(|| WarningDto {
        code: W_TILE_UNEVEN,
        params: BTreeMap::new(),
    });
    let pdf = preset_warnings(p).into_iter().map(|w| match w {
        Warning::PdfPageTooLarge { min_dpi } => WarningDto {
            code: W_PDF_PAGE_TOO_LARGE,
            params: BTreeMap::from([("dpi", min_dpi.to_string())]),
        },
    });
    tile.into_iter().chain(pdf).collect()
}
