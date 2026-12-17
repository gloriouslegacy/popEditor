// projects 명령 테스트(commands.rs 의 `mod tests`): 생성 검사·자산 복사(첨부 tmp·로고 presets/assets)·이름 기본값·이름 변경 오류·
// 자동 저장 검사와 쓰기 실패 E_SAVE(T10.2 백엔드)·최신 프리셋 재적용(T10.6). 임시 데이터 폴더만 쓴다.
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::value::to_raw_value;
use serde_json::{json, Value};

use super::super::create::default_name;
use super::*;
use crate::error::Lang;
use crate::storage::tmp;

const MINIMAL: &str = include_str!("../../../shared/fixtures/project/v1/minimal.json");
const DESIGN: &str = include_str!("../../../shared/fixtures/design/v1/basic.json");
const NOW: &str = "2026-12-09T10:00:00+09:00";
const LATER: &str = "2026-12-09T10:00:05+09:00";
/// basic.json 의 상품 사진 키.
const PHOTO: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08.png";
const LOGO: &str = "2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae.svg";
const MISSING: &str = "ffffffffffffffff";

fn preset() -> Value {
    serde_json::from_str::<Value>(MINIMAL).unwrap()["preset"].clone()
}

/// 상품 사진 첨부 1개, 로고 자리에 프리셋 로고를 둔 생성 요청(JSON — 화면이 보내는 모양).
fn request_json() -> Value {
    let mut preset = preset();
    preset["brand"]["logos"] = json!([LOGO]);
    let mut design: Value = serde_json::from_str(DESIGN).unwrap();
    design["elements"][1]["src"] = json!(LOGO);
    json!({
        "preset": preset, "design": design,
        "attachments": [{ "key": PHOTO, "name": "상품 사진.png", "mime": "image/png", "w": 1200, "h": 1200 }],
        "templateId": "builtin-sale-portrait", "provider": "claude",
        "prompt": "  봄 시즌 세일: 전 품목 30% 할인 행사  "
    })
}

fn request(edit: impl FnOnce(&mut Value)) -> CreateRequest {
    let mut v = request_json();
    edit(&mut v);
    serde_json::from_value(v).unwrap()
}

fn json_of(v: &impl Serialize) -> Value {
    serde_json::to_value(v).unwrap()
}

/// 데이터 폴더: 첨부 사진은 tmp, 프리셋 로고는 실제 위치인 presets/assets 에만 둔 저장소.
fn setup(name: &str) -> (TempDir, ProjectStore) {
    let dir = TempDir::new(name);
    let from = tmp::tmp_assets_dir(&dir.0);
    fs::create_dir_all(&from).unwrap();
    fs::write(from.join(PHOTO), b"photo").unwrap();
    let logos = preset_assets(&dir.0);
    fs::create_dir_all(&logos).unwrap();
    fs::write(logos.join(LOGO), b"<svg/>").unwrap();
    let store = ProjectStore::new(&dir.0);
    (dir, store)
}

/// 프리셋 로고의 실제 위치(popasset `preset` 영역).
fn preset_assets(data: &Path) -> PathBuf {
    data.join("presets").join("assets")
}

fn created(store: &ProjectStore) -> ProjectMeta {
    create(store, request(|_| {}), "ko", NOW).expect("created")
}

fn design_json(d: &Path, id: &str) -> Value {
    let path = d.join("projects").join(id).join("design.json");
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn format(field: &str, example: &str) -> AppError {
    AppError::new(ErrorCode::Format, &[("field", field), ("example", example)])
}

#[test]
fn create_copies_tmp_assets_and_builds_meta() {
    let (dir, store) = setup("create");
    let meta = created(&store);
    assert_eq!(meta.id.len(), 16);
    assert_eq!(meta.name, "봄 시즌 세일_ 전 품목 30% 할인");
    assert_eq!(
        (meta.v, meta.created_at.as_str(), meta.updated_at.as_str()),
        (1, NOW, NOW)
    );
    assert_eq!(meta.preset_source_id, "fedcba9876543210");
    assert_eq!(meta.template_id.as_deref(), Some("builtin-sale-portrait"));
    assert_eq!(meta.last_provider.as_deref(), Some("claude"));
    assert_eq!(meta.attachments, [PHOTO]);
    assert_eq!(meta.assets.keys().collect::<Vec<_>>(), [PHOTO]);
    assert_eq!(meta.assets[PHOTO].name, "상품 사진.png");
    let assets = dir.0.join("projects").join(&meta.id).join("assets");
    assert_eq!(fs::read(assets.join(PHOTO)).unwrap(), b"photo");
    assert_eq!(fs::read(assets.join(LOGO)).unwrap(), b"<svg/>");
    let opened = store.open(&meta.id).unwrap().expect("opens");
    assert_eq!(json_of(&opened.design), request_json()["design"]);
    assert_eq!(json_of(&opened.meta), json_of(&meta));
}

#[test]
fn create_rejects_bad_input_without_leaving_a_folder() {
    let (dir, store) = setup("create-reject");
    let range = [("field", "prompt"), ("min", "0"), ("max", "2000")];
    let too_many = [("field", "attachments"), ("n", "10")];
    let photo = json!({ "key": PHOTO, "name": "a.png", "mime": "image/png", "w": 1, "h": 1 });
    let rows: Vec<(CreateRequest, AppError)> = vec![
        (
            request(|v| v["prompt"] = json!("가".repeat(2001))),
            AppError::new(ErrorCode::Range, &range),
        ),
        (
            request(|v| v["attachments"] = json!(vec![photo.clone(); 11])),
            AppError::new(ErrorCode::TooMany, &too_many),
        ),
        (
            request(|v| v["attachments"][0]["key"] = json!("../x.png")),
            format("attachments", "<sha256>.png"),
        ),
        (
            request(|v| v["attachments"] = json!([photo.clone(), photo.clone()])),
            format("attachments", "<sha256>.png"),
        ),
        (
            request(|v| v["attachments"][0]["name"] = json!("가".repeat(256))),
            format("attachments", "<sha256>.png"),
        ),
        (
            request(|v| v["provider"] = json!("p".repeat(256))),
            format("provider", "claude"),
        ),
        (
            request(|v| v["preset"]["dpi"] = json!(1)),
            format("preset", "Preset"),
        ),
        // canvas ≠ 프리셋 · 첨부도 로고도 아닌 이미지 src
        (
            request(|v| v["preset"]["w"] = json!(1000)),
            format("L_FIELD_DESIGN", "Design"),
        ),
        (
            request(|v| v["attachments"] = json!([])),
            format("L_FIELD_DESIGN", "Design"),
        ),
        (
            request(|v| v["preset"]["brand"]["logos"] = json!([])),
            format("L_FIELD_DESIGN", "Design"),
        ),
    ];
    for (i, (req, want)) in rows.into_iter().enumerate() {
        let got = create(&store, req, "ko", NOW).map(|m| m.id);
        assert_eq!(got, Err(want), "row {i}");
    }
    // T14.8: 화면 언어 인자는 `ko`·`en` 만.
    for bad in ["", "KO", "ja", "ko-KR", "system"] {
        let got = create(&store, request(|_| {}), bad, NOW).map(|m| m.id);
        assert_eq!(got, Err(format("language", "ko")), "{bad:?}");
    }
    assert!(!dir.0.join("projects").exists(), "no project folder");
    // tmp 에 없는 첨부 = E_SAVE(상대 경로), 반쯤 만든 폴더 없음.
    fs::remove_file(tmp::tmp_assets_dir(&dir.0).join(PHOTO)).unwrap();
    let err = create(&store, request(|_| {}), "ko", NOW).unwrap_err();
    let rel = format!("assets/{PHOTO}");
    assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", &rel)]));
    assert_eq!(fs::read_dir(dir.0.join("projects")).unwrap().count(), 0);
}

/// 로고는 presets/assets 에서만 복사한다: tmp 에만 있거나 링크면 E_SAVE, 반쯤 만든 폴더 없음.
#[test]
fn create_copies_logo_only_from_preset_assets() {
    let (dir, store) = setup("create-logo");
    let logo = preset_assets(&dir.0).join(LOGO);
    fs::rename(&logo, tmp::tmp_assets_dir(&dir.0).join(LOGO)).unwrap();
    let rel = format!("assets/{LOGO}");
    let want = Err(AppError::new(ErrorCode::Save, &[("path", &rel)]));
    let attempt = || create(&store, request(|_| {}), "ko", NOW).map(|m| m.id);
    assert_eq!(attempt(), want);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(tmp::tmp_assets_dir(&dir.0).join(LOGO), &logo).unwrap();
        assert_eq!(attempt(), want);
    }
    assert_eq!(fs::read_dir(dir.0.join("projects")).unwrap().count(), 0);
}

#[test]
fn default_name_takes_prompt_head_or_falls_back() {
    let rows = [
        ("", "새 프로젝트"),
        ("   ", "새 프로젝트"),
        ("CON", "새 프로젝트"),
        ("세일...", "새 프로젝트"),
        ("a/b:c", "a_b_c"),
        ("봄\t세일\n전단", "봄_세일_전단"),
        (
            "일이삼사오육칠팔구십일이삼사오육칠팔구십 넘침",
            "일이삼사오육칠팔구십일이삼사오육칠팔구십",
        ),
        (
            "가나다라마바사아자차카타파하가나다라마 바",
            "가나다라마바사아자차카타파하가나다라마",
        ),
    ];
    for (prompt, want) in rows {
        assert_eq!(default_name(prompt, Lang::Ko), want, "{prompt:?}");
        let en = want.replace("새 프로젝트", "New project");
        assert_eq!(default_name(prompt, Lang::En), en, "{prompt:?}");
    }
}

/// T14.10: 빈 프롬프트의 이름은 만든 때 화면 언어 문구로 저장되고, 프롬프트가 있으면 언어와 무관하다.
#[test]
fn create_names_empty_prompt_in_screen_language() {
    let (_dir, store) = setup("create-lang");
    let name = |prompt: &str, lang: &str| {
        let req = request(|v| v["prompt"] = json!(prompt));
        create(&store, req, lang, NOW).expect("created").name
    };
    assert_eq!(name("", "ko"), "새 프로젝트");
    assert_eq!(name("", "en"), "New project");
    assert_eq!(name("Spring sale", "ko"), "Spring sale");
    assert_eq!(name("봄 세일", "en"), "봄 세일");
}

#[test]
fn rename_trims_and_rejects_bad_names_without_writing() {
    let (_dir, store) = setup("rename");
    let meta = created(&store);
    let renamed = rename(&store, &meta.id, "  새 이름 ", LATER)
        .unwrap()
        .expect("exists");
    assert_eq!(
        (renamed.name.as_str(), renamed.updated_at.as_str()),
        ("새 이름", LATER)
    );
    let range = [("field", "name"), ("min", "1"), ("max", "60")];
    let long = "가".repeat(61);
    let rows = [
        (
            "  ",
            AppError::new(ErrorCode::Required, &[("field", "name")]),
        ),
        (long.as_str(), AppError::new(ErrorCode::Range, &range)),
        ("a:b", AppError::new(ErrorCode::Filename, &[])),
        ("CON", AppError::new(ErrorCode::Filename, &[])),
        ("끝.", AppError::new(ErrorCode::Filename, &[])),
    ];
    for (name, want) in rows {
        assert_eq!(
            rename(&store, &meta.id, name, NOW).map(|_| ()),
            Err(want),
            "{name:?}"
        );
    }
    assert!(rename(&store, &meta.id, &"가".repeat(60), NOW).is_ok());
    assert!(rename(&store, MISSING, "x", NOW).unwrap().is_none());
    let opened = store.open(&meta.id).unwrap().expect("opens");
    assert_eq!(opened.meta.name, "가".repeat(60));
}

#[test]
fn save_design_checks_against_project_preset() {
    let (dir, store) = setup("save");
    let meta = created(&store);
    let mut changed = request_json()["design"].clone();
    changed["canvas"]["background"] = json!("#112233");
    let design: Design = serde_json::from_value(changed.clone()).unwrap();
    let saved = save_design(&store, &meta.id, &design, LATER)
        .unwrap()
        .expect("exists");
    assert_eq!(saved.updated_at, LATER);
    assert_eq!(design_json(&dir.0, &meta.id), changed);
    let mut wrong = changed.clone();
    wrong["canvas"]["w"] = json!(1000);
    let wrong: Design = serde_json::from_value(wrong).unwrap();
    let err = save_design(&store, &meta.id, &wrong, NOW).unwrap_err();
    assert_eq!(err, format("L_FIELD_DESIGN", "Design"));
    assert_eq!(
        design_json(&dir.0, &meta.id),
        changed,
        "rejected design not written"
    );
    assert!(save_design(&store, MISSING, &design, NOW)
        .unwrap()
        .is_none());
}

/// T8.8·T8.6(301) 백엔드: 화면 검사를 건너뛴 값도 저장 경계(validate_design)에서 거부, design.json 그대로.
/// 응답은 E_FORMAT(L_FIELD_DESIGN), 어긴 칸·종류는 원인에.
#[test]
fn save_design_rejects_values_that_skipped_screen_checks() {
    let (dir, store) = setup("save-direct");
    let meta = created(&store);
    let original = design_json(&dir.0, &meta.id);
    // 요소 2 = 텍스트(title), 요소 0 = 이미지(product).
    let rows = [
        (2, "x", json!(-16385), "Range"),
        (2, "x", json!(32769), "Range"),
        (2, "y", json!(-16385), "Range"),
        (2, "y", json!(32769), "Range"),
        (2, "size", json!(0), "Range"),
        (2, "size", json!(2001), "Range"),
        (2, "text", json!("가".repeat(501)), "Range"),
        (2, "color", json!("#12345"), "Format"),
        (0, "aiNote", json!("가".repeat(301)), "Range"),
    ];
    for (i, key, value, kind) in rows {
        let mut bad = original.clone();
        bad["elements"][i][key] = value;
        let bad: Design = serde_json::from_value(bad).unwrap();
        let err = save_design(&store, &meta.id, &bad, LATER).unwrap_err();
        assert_eq!(err, format("L_FIELD_DESIGN", "Design"), "{key}");
        let cause = format!("field: \"elements.{key}\", kind: {kind}");
        assert!(
            err.cause().is_some_and(|c| c.contains(&cause)),
            "{key} {:?}",
            err.cause()
        );
    }
    assert_eq!(design_json(&dir.0, &meta.id), original, "nothing written");
}

/// T24.5: 저장 경계가 받은 JSON — 목록 밖 정렬 `justify` 는 E_FORMAT(L_FIELD_DESIGN), 상한+1 바이트는 파싱 전 E_RANGE,
/// 정확히 상한·정상 시안은 통과하고 정상 시안은 그대로 저장된다.
#[test]
fn t24_5_save_boundary_rejects_out_of_format_and_oversized_json() {
    let (dir, store) = setup("t24_5");
    let meta = created(&store);
    let original = design_json(&dir.0, &meta.id);
    let raw = |v: &Value| to_raw_value(v).unwrap();
    let mut bad = original.clone();
    bad["elements"][2]["align"] = json!("justify");
    let err = parse_design(&raw(&bad)).unwrap_err();
    assert_eq!(err, format("L_FIELD_DESIGN", "Design"));
    assert!(err.cause().is_some_and(|c| c.contains("justify")));
    // 객체 안 공백으로 길이를 맞춘다(끝 공백은 RawValue 가 잘라낸다).
    let text = serde_json::to_string(&original).unwrap();
    let padded = |len: usize| {
        let body = format!("{{{}{}", " ".repeat(len - text.len()), &text[1..]);
        RawValue::from_string(body).unwrap()
    };
    let max = popeditor_core::limits::get().design_file_max_bytes;
    let range = AppError::new(
        ErrorCode::Range,
        &[
            ("field", "L_FIELD_DESIGN"),
            ("min", "1"),
            ("max", &max.to_string()),
        ],
    );
    assert_eq!(parse_design(&padded(max + 1)).unwrap_err(), range);
    assert!(parse_design(&padded(max)).is_ok(), "exactly max accepted");
    let mut changed = original.clone();
    changed["canvas"]["background"] = json!("#112233");
    let design = parse_design(&raw(&changed)).expect("valid design parses");
    save_design(&store, &meta.id, &design, LATER)
        .unwrap()
        .expect("exists");
    assert_eq!(design_json(&dir.0, &meta.id), changed);
}

/// T10.2 백엔드: design.json 을 쓸 수 없으면 E_SAVE(데이터 폴더 상대 경로), project.json 은 그대로.
#[test]
fn t10_2_write_failure_is_e_save_and_meta_is_untouched() {
    let (dir, store) = setup("t10_2");
    let meta = created(&store);
    let folder = dir.0.join("projects").join(&meta.id);
    fs::remove_file(folder.join("design.json")).unwrap();
    fs::create_dir_all(folder.join("design.json").join("block")).unwrap();
    let design: Design = serde_json::from_value(request_json()["design"].clone()).unwrap();
    let err = save_design(&store, &meta.id, &design, LATER).unwrap_err();
    let rel = format!("projects/{}/design.json", meta.id);
    assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", &rel)]));
    assert!(err
        .cause()
        .is_some_and(|c| c.contains("project write failed")));
    let meta_now: Value =
        serde_json::from_slice(&fs::read(folder.join("project.json")).unwrap()).unwrap();
    assert_eq!(meta_now["updatedAt"], NOW);
    let leftovers = fs::read_dir(&folder).unwrap().filter(|e| {
        e.as_ref()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp")
    });
    assert_eq!(leftovers.count(), 0);
}

/// T10.6: 최신 프리셋(같은 원래 id, 세로 → 정사각)으로 균일 맞춤. design.json·project.json 둘 다 바뀌고 새 Store 로 읽어도 같다.
#[test]
fn t10_6_reapply_refits_design_and_replaces_preset_copy() {
    let (dir, store) = setup("t10_6");
    let meta = created(&store);
    let mut latest = request_json()["preset"].clone();
    latest["h"] = json!(1080);
    latest["name"] = json!("본관 1F 정사각");
    let latest: Preset = serde_json::from_value(latest).unwrap();
    let original: Design = serde_json::from_value(request_json()["design"].clone()).unwrap();
    let expected = json_of(&refit(original, 1080, 1080));
    let latest_json = json_of(&latest);
    let result = reapply(&store, &meta.id, latest, LATER)
        .unwrap()
        .expect("exists");
    assert_eq!(json_of(&result.design), expected);
    assert_eq!(result.design.canvas.h, 1080);
    assert_eq!(json_of(&result.meta.preset), latest_json);
    assert_eq!(
        (
            result.meta.updated_at.as_str(),
            result.meta.preset_source_id.as_str()
        ),
        (LATER, "fedcba9876543210")
    );
    let reopened = ProjectStore::new(&dir.0)
        .open(&meta.id)
        .unwrap()
        .expect("opens");
    assert_eq!(json_of(&reopened), json_of(&result));
    // 다른 프리셋 id·잘못된 프리셋 = E_FORMAT(preset), 아무것도 바뀌지 않음. 없는 id = null.
    let mut other = latest_json.clone();
    other["id"] = json!("0000000000000000");
    let other: Preset = serde_json::from_value(other).unwrap();
    assert_eq!(
        reapply(&store, &meta.id, other, NOW).map(|_| ()),
        Err(format("preset", "Preset"))
    );
    let mut bad = latest_json.clone();
    bad["w"] = json!(1);
    let bad: Preset = serde_json::from_value(bad).unwrap();
    assert_eq!(
        reapply(&store, &meta.id, bad, NOW).map(|_| ()),
        Err(format("preset", "Preset"))
    );
    let after = store.open(&meta.id).unwrap().expect("opens");
    assert_eq!(json_of(&after), json_of(&result));
    let again: Preset = serde_json::from_value(latest_json).unwrap();
    assert!(reapply(&store, MISSING, again, NOW).unwrap().is_none());
}

/// 테스트마다 다른 데이터 폴더. 끝나면 지운다.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("popeditor-project-cmds-{pid}-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear stale test dir");
        }
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("test dir cleanup failed {}: {e}", self.0.display());
        }
    }
}
