// templates: 기본 10종 + 내 템플릿 목록·저장·삭제 명령과 crate 안 `load`(명세 F4, design-format F3).
// core 검증 결과를 E_ 코드로 바꾸는 곳은 여기(명령 경계)뿐이다.
mod builtin;
mod store;

use std::cmp::Ordering;
use std::time::Instant;

use log::Level;
use popeditor_core::{validate_design, validate_preset, Design, InvalidKind, Preset, Template};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::State;

use crate::error::{AppError, ErrorCode};
pub(crate) use store::TemplateStore;

/// 수치 한계 단일 원천. 템플릿 이름 1~40 은 프리셋 이름과 같은 칸을 쓴다.
const LIMITS_JSON: &str = include_str!("../../../shared/limits.json");
/// 로그에 남기는 이름 상한(char).
const LOG_NAME_CHARS: usize = 40;

/// 갤러리 한 칸. 방향은 저장하지 않고 기준 캔버스로 계산(landscape | portrait | square).
#[derive(Debug, Serialize)]
pub(crate) struct TemplateItem {
    id: String,
    name: String,
    orientation: &'static str,
    builtin: bool,
    design: Design,
}

impl From<Template> for TemplateItem {
    fn from(t: Template) -> Self {
        Self {
            orientation: match t.design.canvas.w.cmp(&t.design.canvas.h) {
                Ordering::Greater => "landscape",
                Ordering::Less => "portrait",
                Ordering::Equal => "square",
            },
            builtin: builtin::is_builtin(&t.id),
            id: t.id,
            name: t.name,
            design: t.design,
        }
    }
}

/// 기본 10종(세로 5 → 가로 5) 다음에 내 템플릿(이름순). 손상 파일은 빠진다.
#[tauri::command]
pub(crate) fn templates_list(
    store: State<'_, TemplateStore>,
) -> Result<Vec<TemplateItem>, AppError> {
    let call = Call::start("list", String::new());
    let result = store::list(&store);
    call.finish(Level::Debug, result, |v| format!("count={}", v.len()))
}

/// 시안을 새 내 템플릿으로 저장(늘 새 id). 텍스트는 자리표시, 이미지는 자리만 남는다.
#[tauri::command]
pub(crate) fn templates_save(
    store: State<'_, TemplateStore>,
    name: String,
    design: Value,
) -> Result<TemplateItem, AppError> {
    let call = Call::start("save", format!("name={:?}", clip(&name, LOG_NAME_CHARS)));
    let result = store::save(&store, name, design).map(TemplateItem::from);
    call.finish(Level::Info, result, |t| format!("id={:?}", clip(&t.id, 6)))
}

/// 내 템플릿 삭제. 기본 템플릿 = E_READONLY, 없는 id·형식 밖 id 는 성공(멱등).
#[tauri::command]
pub(crate) fn templates_delete(
    store: State<'_, TemplateStore>,
    id: String,
) -> Result<(), AppError> {
    let call = Call::start("delete", format!("id={:?}", clip(&id, 6)));
    let result = store::delete(&store, &id);
    call.finish(Level::Info, result, |found| format!("found={found}"))
        .map(drop)
}

/// 자동 배정 후보 전부(jobs 용): 기본 10종 다음 내 템플릿(순서 없음). 손상 파일은 빠진다.
pub(crate) fn candidates(store: &TemplateStore) -> Result<Vec<Template>, AppError> {
    Ok(builtin::all().into_iter().chain(store.all()?).collect())
}

/// 템플릿 하나(jobs 용, 기본 포함). 형식 밖 id·없는 파일 = None, 손상 = E_FILE_BROKEN.
pub(crate) fn load(store: &TemplateStore, id: &str) -> Result<Option<Template>, AppError> {
    if builtin::is_builtin(id) {
        return Ok(builtin::all().into_iter().find(|t| t.id == id));
    }
    if !store::is_valid_id(id) {
        return Ok(None);
    }
    store.read(id)
}

/// 명령 한 번의 로그 맥락(`templates:` target): 동작·맥락(id 앞 6자·이름)·시작 시각.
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

    /// 결과 한 줄(종단): 성공은 `level`, 실패는 `e.level()`·원인 포함(baseline D6-1).
    fn finish<T>(
        self,
        level: Level,
        result: Result<T, AppError>,
        ok: impl FnOnce(&T) -> String,
    ) -> Result<T, AppError> {
        let (op, ctx, ms) = (self.op, self.ctx, self.started.elapsed().as_millis());
        match &result {
            Ok(v) => {
                log::log!(target: "templates", level, "{op} result=ok {ctx} {} ms={ms}", ok(v))
            }
            Err(e) => {
                log::log!(target: "templates", e.level(), "{op} result=rejected {ctx} {} ms={ms}", e.for_log())
            }
        }
        result
    }
}

/// 로그용 앞 `max` 자.
fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// 정규화된 템플릿의 이름(1~40)·기준 캔버스 크기·시안 검사. 첫 오류 하나로 거부.
/// 이름은 E_REQUIRED·E_RANGE(field name), 시안 쪽은 사용자가 고칠 칸이 없어 E_FORMAT(field design) + 원인.
fn check(t: &Template) -> Result<(), AppError> {
    let frame = frame(t);
    for invalid in validate_preset(&frame) {
        match (invalid.field, &invalid.kind) {
            // 템플릿 이름은 파일 이름에 쓰지 않는다(F4 에 E_FILENAME 없음).
            ("name", InvalidKind::Filename) => {}
            ("name", InvalidKind::Required) => {
                return Err(AppError::new(ErrorCode::Required, &[("field", "name")]));
            }
            ("name", _) => {
                let (min, max) = (limit("presetNameMinChars"), limit("presetNameMaxChars"));
                let params = [
                    ("field", "name"),
                    ("min", &min.to_string()),
                    ("max", &max.to_string()),
                ];
                return Err(AppError::new(ErrorCode::Range, &params));
            }
            _ => return Err(design_error(format_args!("{invalid:?}"))),
        }
    }
    match validate_design(&t.design, &frame).first() {
        Some(invalid) => Err(design_error(format_args!("{invalid:?}"))),
        None => Ok(()),
    }
}

/// core 검사 함수가 받는 프리셋 자리: 템플릿 이름·기준 캔버스만 뜻이 있고 나머지는 늘 통과하는 값.
fn frame(t: &Template) -> Preset {
    let font = json!({ "family": "Pretendard", "weight": 400 });
    serde_json::from_value(json!({
        "v": 1, "id": "", "name": t.name, "w": t.design.canvas.w, "h": t.design.canvas.h,
        "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72, "colorSpace": "srgb",
        "fileNamePattern": "{n}",
        "brand": { "logos": [], "colors": [], "titleFont": font, "bodyFont": font,
            "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
        "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 }, "logoAnchor": "none"
    }))
    .expect("fixed preset frame matches Preset")
}

fn design_error(cause: impl std::fmt::Display) -> AppError {
    let params = [("field", "design"), ("example", "Design")];
    AppError::new(ErrorCode::Format, &params).with_cause(cause)
}

fn limit(key: &str) -> usize {
    let limits: Value = serde_json::from_str(LIMITS_JSON).expect("embedded limits.json parses");
    let n = limits[key].as_u64().expect("limits.json key is a number");
    n as usize
}
