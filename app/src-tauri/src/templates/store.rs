// templates::store: `templates/<id>.json` 읽기·쓰기·목록·삭제와 이름 중복 검사, 저장 흐름(명세 F4).
// 파일 쓰기는 storage::write_atomic 만 거친다. 저장·삭제는 `lock()` 안에서 직렬화한다.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use popeditor_core::migrate::{self, Format};
use popeditor_core::{
    normalize_template, validate_preset_name_unique, Design, ElementKind, Role, Template,
};
use serde_json::Value;

use super::{builtin, check, design_error, limit, TemplateItem};
use crate::error::{AppError, ErrorCode};
use crate::storage::{self, id};

const DIR: &str = "templates";
const ID_HEX_LEN: usize = 16;
/// 이보다 큰 `<id>.json` 은 쓰지 않고(E_FILE_SIZE), 읽을 때는 손상 취급.
const MAX_FILE_MB: u64 = 1;
const MAX_FILE_BYTES: u64 = MAX_FILE_MB << 20;

/// 내 템플릿 저장소(boot 가 데이터 폴더로 만들어 manage). 메모리 사본 없이 매번 파일을 읽는다.
pub(crate) struct TemplateStore {
    dir: PathBuf,
    lock: Mutex<()>,
}

impl TemplateStore {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join(DIR),
            lock: Mutex::new(()),
        }
    }

    /// 저장·중복 검사·삭제를 한 줄로 세운다(읽기만 하는 목록·조회는 잡지 않음 — 쓰기는 rename 으로 원자적).
    fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `id` 는 [`is_valid_id`] 를 통과한 값.
    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// 없으면 None. 읽기·형식 실패 = E_FILE_BROKEN(자기 파일 손상 → fault, 사유는 원인으로).
    pub(super) fn read(&self, id: &str) -> Result<Option<Template>, AppError> {
        read_file(&self.path(id), id).map_err(|err| {
            let e = AppError::new(ErrorCode::FileBroken, &[("file", &rel(id))]);
            e.with_cause(err).fault()
        })
    }

    /// 읽을 수 있는 내 템플릿 전부(순서 없음). 손상 파일은 빼고 WARN 한 줄. 폴더가 없으면 빈 목록.
    fn all(&self) -> Result<Vec<Template>, AppError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                let err = AppError::new(ErrorCode::FileBroken, &[("file", DIR)]);
                let cause = format!("dir kind={:?} {e}", e.kind());
                return Err(err.with_cause(cause).fault());
            }
        };
        let (mut out, mut skipped) = (Vec::new(), Vec::new());
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    skipped.push(format!("entry: {e}"));
                    continue;
                }
            };
            let name = entry.file_name();
            let id = name.to_str().and_then(|n| n.strip_suffix(".json"));
            let Some(id) = id.filter(|id| is_valid_id(id)) else {
                continue;
            };
            match read_file(&entry.path(), id) {
                Ok(Some(t)) => out.push(t),
                Ok(None) => {}
                Err(err) => skipped.push(format!("{id}.json: {err}")),
            }
        }
        if !skipped.is_empty() {
            log::warn!(target: "templates", "corrupt templates skipped dir={DIR} count={} files={skipped:?}", skipped.len());
        }
        Ok(out)
    }

    /// `<id>.json` 을 원자적으로 쓴다. 다시 읽을 수 없는 크기 = E_FILE_SIZE, 쓰기 실패 = E_SAVE.
    fn write(&self, t: &Template) -> Result<(), AppError> {
        let bytes = serde_json::to_vec_pretty(t).expect("Template always serializes to JSON");
        if bytes.len() as u64 > MAX_FILE_BYTES {
            let limit = MAX_FILE_MB.to_string();
            let params = [("file", t.name.as_str()), ("limit", &limit)];
            let err = AppError::new(ErrorCode::FileSize, &params);
            return Err(err.with_cause(format_args!("bytes={}", bytes.len())));
        }
        fs::create_dir_all(&self.dir)
            .and_then(|()| storage::write_atomic(&self.path(&t.id), &bytes))
            .map_err(|e| {
                let err = AppError::new(ErrorCode::Save, &[("path", &rel(&t.id))]);
                err.with_cause(format!("write kind={:?} {e}", e.kind()))
            })
    }
}

/// 화면에 보낼 수 있는 데이터 폴더 기준 상대 이름(절대 경로는 로그에도 오류에도 넣지 않음).
fn rel(id: &str) -> String {
    format!("{DIR}/{id}.json")
}

/// 없으면 Ok(None). JSON·형식 버전·타입 오류, 내용 id 가 파일 이름과 다르면 Err(사유).
fn read_file(path: &Path, id: &str) -> Result<Option<Template>, String> {
    let size = fs::metadata(path).map_or(0, |m| m.len()); // 없음·실패는 아래 read 가 보고
    if size > MAX_FILE_BYTES {
        return Err(format!("size={size} over max={MAX_FILE_BYTES}"));
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("read kind={:?} {e}", e.kind())),
    };
    let json = serde_json::from_slice(&bytes).map_err(|e| format!("json {e}"))?;
    // shortcut: 변환 단계(STEPS)가 아직 없어 migrated_from 은 늘 None — 첫 단계 도입 때 .v<n>.bak 보관 추가.
    let t = migrate::read::<Template>(json)
        .map_err(|e| format!("format {e}"))?
        .value;
    if t.id != id {
        return Err("id differs from file name".to_owned());
    }
    Ok(Some(t))
}

/// 저장 ID 형식: 소문자 16 hex.
pub(super) fn is_valid_id(id: &str) -> bool {
    id.len() == ID_HEX_LEN && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// 기본(파일 순서) 다음에 내 템플릿(이름순, 같은 이름은 id 순).
pub(super) fn list(store: &TemplateStore) -> Result<Vec<TemplateItem>, AppError> {
    let mut mine = store.all()?;
    mine.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    let all = builtin::all().into_iter().chain(mine);
    Ok(all.map(TemplateItem::from).collect())
}

/// 새 내 템플릿: 시안 읽기 → 자리표시로 바꿈 → 검사 → 이름 중복(기본 포함) → 새 id 로 원자적 쓰기.
pub(super) fn save(
    store: &TemplateStore,
    name: String,
    design: Value,
) -> Result<Template, AppError> {
    let mut t = Template {
        v: Template::STEPS.len() as u32 + 1,
        id: String::new(),
        name,
        design: parse_design(design)?,
    };
    normalize_template(&mut t);
    blank(&mut t.design);
    check(&t)?;
    let _guard = store.lock();
    check_unique(&store.all()?, &t.name)?;
    t.id = id::fresh(DIR, |k| store.path(k).is_file(), || id::new_id(DIR))?;
    store.write(&t)?;
    Ok(t)
}

/// 화면이 보낸 시안. 요소 개수 상한을 먼저 보고, 형식 버전·모양이 어긋나면 E_FORMAT.
fn parse_design(design: Value) -> Result<Design, AppError> {
    let count = design["elements"].as_array().map_or(0, Vec::len);
    if count > limit("elementsMax") {
        return Err(design_error(format_args!("elements={count}")));
    }
    let loaded = migrate::read::<Design>(design).map_err(design_error)?;
    Ok(loaded.value)
}

/// 시안 → 템플릿(F4): 텍스트는 role 별 자리표시 문구, 이미지는 자리만, 도형·배치·스타일은 그대로. 색은 대문자(F2).
/// shortcut: core `from_design` 이 아직 없어 여기 둔다, H5 가 만들면 그것으로 바꾼다.
fn blank(design: &mut Design) {
    design.canvas.background.make_ascii_uppercase();
    for el in &mut design.elements {
        match &mut el.kind {
            ElementKind::Text(t) => {
                t.text = placeholder(el.role.as_ref()).to_owned();
                t.color.make_ascii_uppercase();
            }
            ElementKind::Image(i) => i.src = None,
            ElementKind::Shape(s) => {
                let stroke = s.stroke.iter_mut().map(|k| &mut k.color);
                s.fill
                    .iter_mut()
                    .chain(stroke)
                    .for_each(|c| c.make_ascii_uppercase());
            }
        }
    }
}

fn placeholder(role: Option<&Role>) -> &'static str {
    match role {
        Some(Role::Title) => "제목",
        Some(Role::Subtitle) => "부제목",
        Some(Role::Body) => "본문",
        Some(Role::Price) => "가격",
        Some(Role::Required) => "필수 문구",
        Some(Role::Logo | Role::Product | Role::Background | Role::Deco) | None => "텍스트",
    }
}

/// 이름 중복(F4): 내 템플릿 + 기본, 앞뒤 공백을 빼고 대소문자 무시. 판정은 core.
fn check_unique(mine: &[Template], name: &str) -> Result<(), AppError> {
    let key = |s: &str| s.trim().to_lowercase();
    let builtins = builtin::all();
    let others: Vec<String> = mine.iter().chain(&builtins).map(|t| key(&t.name)).collect();
    let others: Vec<&str> = others.iter().map(String::as_str).collect();
    validate_preset_name_unique(&key(name), &others)
        .map_err(|_| AppError::new(ErrorCode::DupName, &[("field", "name")]))
}

/// 지웠으면 true, 없거나 형식 밖 id 면 false. 기본 템플릿 = E_READONLY, 삭제 실패 = E_SAVE.
pub(super) fn delete(store: &TemplateStore, id: &str) -> Result<bool, AppError> {
    if builtin::is_builtin(id) {
        return Err(AppError::new(ErrorCode::ReadOnly, &[]));
    }
    if !is_valid_id(id) {
        return Ok(false);
    }
    let _guard = store.lock();
    match fs::remove_file(store.path(id)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => {
            let err = AppError::new(ErrorCode::Save, &[("path", &rel(id))]);
            Err(err.with_cause(format!("remove kind={:?} {e}", e.kind())))
        }
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
