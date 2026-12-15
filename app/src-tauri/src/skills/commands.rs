// skills::commands: 스킬 관리 명령 skills_list·get·save·delete·set_enabled 와 DTO(F15, s56-structure §1-2).
// IPC 경계에서 문자열 바이트·개수를 store 전에 먼저 거르고, 칸 규칙은 rules::check 가 본다.
// 로그·오류 params 에는 스킬 이름·사용자 글을 싣지 않는다(F14 — 키·숫자·고정 글자만).

use std::time::Instant;

use log::Level;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use self::input::{name_arg, to_meta};
use super::builtin;
use super::frontmatter::{When, Where};
use super::rules;
use super::store::{Skill, SkillStore};
use crate::error::{AppError, ErrorCode};
use crate::settings::SettingsStore;

/// 목록 한 줄. 기본 스킬은 화면이 그 언어로 보이도록 제목·설명 문구 키를 함께 보낸다(F14).
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillRow {
    name: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title_key: Option<&'static str>,
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description_key: Option<&'static str>,
    when: &'static str,
    #[serde(rename = "where")]
    place: &'static [&'static str],
    enabled: bool,
    builtin: bool,
    body_bytes: usize,
}

/// 편집 폼·복제용: 목록 줄 + 본문.
#[derive(Debug, Serialize)]
pub(crate) struct SkillDoc {
    #[serde(flatten)]
    row: SkillRow,
    body: String,
}

/// `exists` = 같은 이름의 내 스킬(손상 폴더 포함)이 있어 덮어쓰기 확인이 필요함(오류 아님, 아무것도 쓰지 않음).
#[derive(Debug, Serialize)]
pub(crate) struct SaveOutcome {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    row: Option<SkillRow>,
}

/// 저장 폼 값. `original` = 편집 중인 스킬 이름(새로 만들기·복제는 null).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillInput {
    original: Option<String>,
    name: String,
    title: String,
    description: String,
    body: String,
    when: String,
    #[serde(rename = "where")]
    place: Vec<String>,
    overwrite: bool,
}

impl From<Skill> for SkillRow {
    fn from(s: Skill) -> Self {
        let keys = builtin::get(&s.meta.name).filter(|_| s.builtin);
        Self {
            title_key: keys.map(|b| b.title_key),
            description_key: keys.map(|b| b.desc_key),
            when: match s.meta.when {
                When::Auto => "auto",
                When::Manual => "manual",
            },
            place: match s.meta.place {
                Where::Both => &["generate", "edit"],
                Where::Generate => &["generate"],
                Where::Edit => &["edit"],
            },
            enabled: s.meta.enabled,
            builtin: s.builtin,
            body_bytes: s.body.len(),
            name: s.meta.name,
            title: s.meta.title,
            description: s.meta.description,
        }
    }
}

/// 기본 4종 다음 내 스킬(이름순). 손상된 내 스킬은 빠진다.
#[tauri::command]
pub(crate) async fn skills_list(app: AppHandle) -> Result<Vec<SkillRow>, AppError> {
    blocking(app, "list", Level::Debug, list).await
}

/// 스킬 하나(기본 포함, 이름 대소문자 무시). 없으면 null, 손상이면 E_FILE_BROKEN.
#[tauri::command]
pub(crate) async fn skills_get(app: AppHandle, name: String) -> Result<Option<SkillDoc>, AppError> {
    blocking(app, "get", Level::Debug, move |s, p| get(s, p, &name)).await
}

/// 새로 만들기·편집·이름 바꾸기·덮어쓰기. 첫 오류 하나로 거부하고 쓰지 않는다.
#[tauri::command]
pub(crate) async fn skills_save(
    app: AppHandle,
    skill: SkillInput,
) -> Result<SaveOutcome, AppError> {
    blocking(app, "save", Level::Info, move |s, p| save(s, p, skill)).await
}

/// 내 스킬 삭제. 기본 스킬 E_READONLY, 없는 이름은 성공(멱등).
#[tauri::command]
pub(crate) async fn skills_delete(app: AppHandle, name: String) -> Result<(), AppError> {
    blocking(app, "delete", Level::Info, move |s, _| delete(s, &name)).await
}

/// 켜기·끄기. 기본 스킬은 settings 칸, 내 스킬은 앞머리. 없으면 null.
#[tauri::command]
pub(crate) async fn skills_set_enabled(
    app: AppHandle,
    name: String,
    enabled: bool,
) -> Result<Option<SkillRow>, AppError> {
    let f = move |s: &SkillStore, p: &SettingsStore| set_enabled(s, p, &name, enabled);
    blocking(app, "set_enabled", Level::Info, f).await
}

fn list(s: &SkillStore, p: &SettingsStore) -> Result<Vec<SkillRow>, AppError> {
    s.list(p)
        .map(|v| v.into_iter().map(SkillRow::from).collect())
}

fn get(s: &SkillStore, p: &SettingsStore, name: &str) -> Result<Option<SkillDoc>, AppError> {
    name_arg(name)?;
    let doc = |s: Skill| SkillDoc {
        body: s.body.clone(),
        row: s.into(),
    };
    Ok(s.get(p, name)?.map(doc))
}

fn delete(s: &SkillStore, name: &str) -> Result<(), AppError> {
    name_arg(name)?;
    s.delete(name)
}

fn set_enabled(
    s: &SkillStore,
    p: &SettingsStore,
    name: &str,
    on: bool,
) -> Result<Option<SkillRow>, AppError> {
    name_arg(name)?;
    Ok(s.set_enabled(p, name, on)?.map(SkillRow::from))
}

/// 검사 순서: 인자 크기·꼴 → 기본 스킬 편집 E_READONLY → 칸 규칙 → 같은 이름(`exists`/덮어쓰기) → 저장.
/// 켜기는 폼 칸이 아니라 편집이면 원래 값, 새로 만들기면 켬(F15 기본값). 다른 이름 위에 덮어쓰면 그 폴더에 쓴 뒤
/// 원래 스킬을 지운다 — 쓰기 실패면 아무것도 바뀌지 않고, 지우기 실패면 두 스킬이 남는다(E_SAVE, 잃는 것 없음).
fn save(s: &SkillStore, p: &SettingsStore, input: SkillInput) -> Result<SaveOutcome, AppError> {
    let mut meta = to_meta(&input)?;
    let original = input.original.as_deref();
    if let Some(o) = original {
        name_arg(o)?;
        if builtin::get(o).is_some() {
            return Err(AppError::new(ErrorCode::ReadOnly, &[]));
        }
        meta.enabled = s.get(p, o)?.is_none_or(|old| old.meta.enabled);
    }
    rules::check(&meta, &input.body)?;
    let renamed = !original.is_some_and(|o| o.eq_ignore_ascii_case(&meta.name));
    let taken = renamed && s.exists(&meta.name)?;
    if taken && !input.overwrite {
        return Ok(outcome("exists", None));
    }
    let saved = if taken {
        let saved = s.save(meta, &input.body, Some(&input.name))?;
        if let Some(o) = original {
            s.delete(o)?;
        }
        saved
    } else {
        s.save(meta, &input.body, original)?
    };
    Ok(outcome("saved", Some(saved.into())))
}

fn outcome(status: &'static str, row: Option<SkillRow>) -> SaveOutcome {
    SaveOutcome { status, row }
}

/// 블로킹 스레드에서 실행하고 종단 한 줄: 성공은 `level`, 실패는 `e.level()`·원인 포함(baseline D6-1). 패닉 = E_IPC.
async fn blocking<T, F>(app: AppHandle, op: &'static str, level: Level, f: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce(&SkillStore, &SettingsStore) -> Result<T, AppError> + Send + 'static,
{
    let started = Instant::now();
    let task = move || f(&app.state::<SkillStore>(), &app.state::<SettingsStore>());
    let result = tauri::async_runtime::spawn_blocking(task)
        .await
        .unwrap_or_else(|e| {
            let panic = matches!(&e, tauri::Error::JoinError(j) if j.is_panic());
            let cmd = format!("skills_{op}");
            Err(AppError::new(ErrorCode::Ipc, &[("cmd", &cmd)])
                .with_cause(format!("task join failed panic={panic}")))
        });
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(_) => log::log!(target: "skills", level, "{op} result=ok ms={ms}"),
        Err(e) => {
            log::log!(target: "skills", e.level(), "{op} result=rejected {} ms={ms}", e.for_log())
        }
    }
    result
}

#[path = "commands_input.rs"]
mod input;

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
