use std::fs;
use std::path::{Path, PathBuf};

use popeditor_core::Design;
use popeditor_render::TextLayout;
use sha2::{Digest as _, Sha256};

use super::*;
use crate::fonts::check::tests::{builtin_data, renamed};
use crate::fonts::layout_bundle;
use crate::fonts::pc::scan;
use crate::fonts::store::tests::TempDir;

const REGULAR: &str = "Pretendard-Regular.otf";

/// `Pretendard` 를 같은 길이(10자) 이름으로 바꾼 Regular 사본.
fn named(family: &str) -> Vec<u8> {
    renamed(REGULAR, "Pretendard", family)
}

fn put(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

/// face `i` 가 `bodies[i]` 를 가리키는 모음(TTC). 테이블 위치에 각 몸통 시작을 더한다.
fn ttc(bodies: &[&[u8]]) -> Vec<u8> {
    let be = |b: &[u8], at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
    let mut out = b"ttcf\x00\x01\x00\x00".to_vec();
    out.extend_from_slice(&(bodies.len() as u32).to_be_bytes());
    let mut base = 12 + 4 * bodies.len() as u32;
    let mut tail = Vec::new();
    for body in bodies {
        out.extend_from_slice(&base.to_be_bytes());
        let mut moved = body.to_vec();
        for i in 0..u16::from_be_bytes([body[4], body[5]]) as usize {
            let at = 12 + i * 16 + 8;
            moved[at..at + 4].copy_from_slice(&(be(body, at) + base).to_be_bytes());
        }
        base += moved.len() as u32;
        tail.extend_from_slice(&moved);
    }
    out.extend_from_slice(&tail);
    out
}

/// PC 폴더 `pc` 를 훑는 목록 + 데이터 폴더 `data` 의 내 폰트.
struct Fixture {
    pc: TempDir,
    pcs: PcFonts,
    store: FontStore,
    _data: TempDir,
}

fn fixture(name: &str) -> Fixture {
    let pc = TempDir::new(&format!("pcc-{name}"));
    let data = TempDir::new(&format!("pcc-{name}-data"));
    let dirs = vec![pc.0.clone()];
    Fixture {
        pcs: PcFonts::with_scan(move || scan(&dirs)),
        store: FontStore::new(&data.0),
        pc,
        _data: data,
    }
}

impl Fixture {
    /// 다시 훑은 마지막 목록에서 (패밀리, 굵기)의 id.
    fn id_of(&self, family: &str, weight: u16) -> String {
        let list = self.pcs.refresh();
        let font = list
            .iter()
            .find(|f| f.family == family && f.weight == weight);
        font.expect("listed").id.clone()
    }

    fn families(&self) -> Vec<(String, u16)> {
        let list = visible(&self.pcs.refresh(), &self.store);
        list.into_iter().map(|f| (f.family, f.weight)).collect()
    }
}

fn format_error() -> AppError {
    let params = [("field", "L_FIELD_FONT"), ("example", "0123456789abcdef")];
    AppError::new(ErrorCode::Format, &params)
}

/// T20.7 목록: 화면 DTO 는 id·family·weight·hangul·variable 만(경로 없음), 내장 패밀리(대소문자 무시)·내 폰트의
/// (패밀리, 굵기)는 빠진다.
#[test]
fn t20_7_list_dto_has_no_path_and_hides_builtin_and_mine() {
    let fx = fixture("list");
    put(&fx.pc.0, "builtin.otf", builtin_data(REGULAR));
    put(&fx.pc.0, "upper.otf", &named("PRETENDARD"));
    put(&fx.pc.0, "brand.otf", &named("BrandSans1"));
    let bold = renamed("Pretendard-Bold.otf", "Pretendard", "BrandSans1");
    put(&fx.pc.0, "brand-bold.otf", &bold);
    put(&fx.pc.0, "other.otf", &named("OtherSans1"));
    fx.store
        .upload("b.otf", &named("BrandSans1"), false)
        .expect("upload");

    let want = [
        ("BrandSans1".to_owned(), 700),
        ("OtherSans1".to_owned(), 400),
    ];
    assert_eq!(fx.families(), want);
    let json = serde_json::to_value(visible(&fx.pcs.refresh(), &fx.store)).unwrap();
    for item in json.as_array().unwrap() {
        let keys: Vec<&String> = item.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["family", "hangul", "id", "variable", "weight"]);
    }
    let text = json.to_string();
    assert!(!text.contains(fx.pc.0.to_str().unwrap()) && !text.contains("other.otf"));
}

/// T20.7 패밀리 앞뒤 공백은 무시한다(업로드 trim 과 같은 규칙): " BrandSans1 " 로 훑힌 폰트는 내 폰트
/// "BrandSans1" 과 겹쳐 목록에서 빠지고, 복사는 읽지 않고 `exists`. render 이름 읽기가 이미 trim 하므로
/// 공백 붙은 패밀리는 목록을 직접 바꿔 만든다.
#[test]
fn t20_7_family_overlap_ignores_surrounding_spaces() {
    let fx = fixture("trim");
    let path = put(&fx.pc.0, "brand.otf", &named("BrandSans1"));
    fx.store
        .upload("b.otf", &named("BrandSans1"), false)
        .expect("upload");
    let dirs = vec![fx.pc.0.clone()];
    let pcs = PcFonts::with_scan(move || {
        let pad = |f: PcFont| PcFont {
            family: format!(" {} ", f.family),
            ..f
        };
        scan(&dirs).into_iter().map(pad).collect()
    });
    let scanned = pcs.refresh();
    assert_eq!(scanned[0].family, " BrandSans1 ");
    assert!(visible(&scanned, &fx.store).is_empty());

    fs::remove_file(&path).unwrap();
    let again = copy(&pcs, &fx.store, &scanned[0].id).expect("exists");
    assert_eq!((again.status, again.bytes), ("exists", 0));
    assert_eq!(again.font.family, "BrandSans1");
}

/// T20.7 빈 값·마지막 목록에 없는 id → E_FORMAT(field L_FIELD_FONT), 입력 거부 레벨.
#[test]
fn t20_7_copy_empty_or_unknown_id_is_e_format() {
    let fx = fixture("bad-id");
    put(&fx.pc.0, "other.otf", &named("OtherSans1"));
    let id = fx.id_of("OtherSans1", 400);
    let fresh = fixture("bad-id-fresh");
    let err = copy(&fresh.pcs, &fresh.store, &id)
        .err()
        .expect("not scanned yet");
    assert_eq!(err, format_error());
    assert_eq!(err.level(), log::Level::Info);
    for bad in ["", "0123456789abcdef", "../other.otf", &id[..15]] {
        let err = copy(&fx.pcs, &fx.store, bad).err();
        assert_eq!(err, Some(format_error()), "{bad:?}");
    }
    assert!(fx.store.entries().is_empty());
}

/// T20.7 처음 복사는 저장, 같은 (패밀리, 굵기)가 이미 있으면 파일을 읽지 않고 성공. 복사 뒤 PC 목록에서 빠진다.
#[test]
fn t20_7_copy_saves_once_then_exists_without_copy() {
    let fx = fixture("copy");
    let path = put(&fx.pc.0, "other.otf", &named("OtherSans1"));
    let id = fx.id_of("OtherSans1", 400);

    let first = copy(&fx.pcs, &fx.store, &id).expect("copy");
    assert_eq!(
        (first.status, first.bytes),
        ("saved", named("OtherSans1").len())
    );
    let json = serde_json::to_value(&first.font).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "family": "OtherSans1", "weight": 400 })
    );
    assert_eq!(fx.store.entries().len(), 1);
    assert!(fx.store.bytes("OtherSans1", 400).is_some());

    fs::remove_file(&path).unwrap();
    let again = copy(&fx.pcs, &fx.store, &id).expect("exists");
    assert_eq!((again.status, again.bytes), ("exists", 0));
    assert_eq!(again.font, first.font);
    assert_eq!(fx.store.entries().len(), 1);
    put(&fx.pc.0, "other.otf", &named("OtherSans1"));
    assert!(fx.families().is_empty());
}

/// T20.7 TTC 는 고른 face 하나만 떼어 낸 독립 폰트로 저장한다.
#[test]
fn t20_7_copy_ttc_saves_chosen_face_only() {
    let fx = fixture("ttc");
    put(
        &fx.pc.0,
        "pair.ttc",
        &ttc(&[&named("TtcFirst01"), &named("TtcSecnd01")]),
    );
    let id = fx.id_of("TtcSecnd01", 400);
    let saved = copy(&fx.pcs, &fx.store, &id).expect("copy face 1");
    assert_eq!(saved.status, "saved");
    let entries = fx.store.entries();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].key.ends_with(".otf"));
    let bytes = fx.store.bytes("TtcSecnd01", 400).expect("stored");
    assert!(bytes.starts_with(b"OTTO"));
    let info = popeditor_render::font_info(&bytes).expect("standalone");
    assert_eq!((info.family.as_str(), info.weight), ("TtcSecnd01", 400));
}

/// T20.7 복사 직전 다시 열어 핸들로 검사: 사라짐·폴더·손상 → E_FILE_BROKEN, 30MB 초과 → E_FILE_SIZE(file 은 id,
/// 업로드 검증에서 걸리면 `<id>.<확장자>`).
#[test]
fn t20_7_copy_rechecks_file_before_reading() {
    let fx = fixture("recheck");
    let path = put(&fx.pc.0, "other.otf", &named("OtherSans1"));
    let id = fx.id_of("OtherSans1", 400);
    let broken = AppError::new(ErrorCode::FileBroken, &[("file", &id)]);
    let size = AppError::new(ErrorCode::FileSize, &[("file", &id), ("limit", "30")]);

    fs::write(&path, [b"OTTO".as_slice(), &[0u8; 200]].concat()).unwrap();
    let name = format!("{id}.otf");
    let junk = AppError::new(ErrorCode::FileBroken, &[("file", &name)]);
    assert_eq!(copy(&fx.pcs, &fx.store, &id).err(), Some(junk));
    let big = fs::File::create(&path).unwrap();
    big.set_len(check::max_upload_bytes() as u64 + 1).unwrap();
    assert_eq!(copy(&fx.pcs, &fx.store, &id).err(), Some(size));
    fs::remove_file(&path).unwrap();
    assert_eq!(copy(&fx.pcs, &fx.store, &id).err(), Some(broken.clone()));
    fs::create_dir(&path).unwrap();
    assert_eq!(copy(&fx.pcs, &fx.store, &id).err(), Some(broken));
    assert!(fx.store.entries().is_empty());
}

/// 목록 뒤 그 경로가 링크로 바뀌면(바깥 파일) 열지 않는다.
#[cfg(unix)]
#[test]
fn t20_7_copy_refuses_path_swapped_for_link() {
    let fx = fixture("link");
    let path = put(&fx.pc.0, "other.otf", &named("OtherSans1"));
    let id = fx.id_of("OtherSans1", 400);
    let outside = TempDir::new("pcc-link-outside");
    let target = put(&outside.0, "x.otf", &named("OtherSans1"));
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();
    let broken = AppError::new(ErrorCode::FileBroken, &[("file", &id)]);
    assert_eq!(copy(&fx.pcs, &fx.store, &id).err(), Some(broken));
    assert!(fx.store.entries().is_empty());
}

/// 내장 패밀리 이름은 업로드와 같이 E_READONLY(화면 목록에는 없지만 마지막 목록 id 로 와도).
#[test]
fn t20_7_copy_builtin_family_is_e_readonly() {
    let fx = fixture("builtin");
    put(&fx.pc.0, "upper.otf", &named("PRETENDARD"));
    let id = fx.id_of("PRETENDARD", 400);
    let err = copy(&fx.pcs, &fx.store, &id).err();
    assert_eq!(err, Some(AppError::new(ErrorCode::ReadOnly, &[])));
    assert!(fx.store.entries().is_empty());
}

/// T20.4 내장 패밀리는 대소문자만 달라도 빠지고, 내 폰트는 (패밀리, 굵기)가 같을 때만 빠진다. 복사한 (B, 400)은
/// 복사 전에 훑은 목록에서도(다시 훑지 않아도) 다시 훑은 목록에서도 빠지고 (B, 700)은 남는다.
#[test]
fn t20_4_list_hides_builtin_case_and_mine_and_copied() {
    let fx = fixture("t204");
    put(&fx.pc.0, "lower.otf", &named("pretendard"));
    put(&fx.pc.0, "a.otf", &named("AlphaSans1"));
    put(
        &fx.pc.0,
        "a-bold.otf",
        &renamed("Pretendard-Bold.otf", "Pretendard", "AlphaSans1"),
    );
    put(&fx.pc.0, "b.otf", &named("BetaSans01"));
    put(
        &fx.pc.0,
        "b-bold.otf",
        &renamed("Pretendard-Bold.otf", "Pretendard", "BetaSans01"),
    );
    fx.store
        .upload("a.otf", &named("AlphaSans1"), false)
        .expect("upload");
    let pair = |f: &str, w: u16| (f.to_owned(), w);
    let before = [
        pair("AlphaSans1", 700),
        pair("BetaSans01", 400),
        pair("BetaSans01", 700),
    ];
    assert_eq!(fx.families(), before);

    let scanned = fx.pcs.refresh();
    let id = fx.id_of("BetaSans01", 400);
    assert_eq!(copy(&fx.pcs, &fx.store, &id).expect("copy").status, "saved");
    let after = [pair("AlphaSans1", 700), pair("BetaSans01", 700)];
    let stale: Vec<_> = visible(&scanned, &fx.store)
        .into_iter()
        .map(|f| (f.family, f.weight))
        .collect();
    assert_eq!(stale, after);
    assert_eq!(fx.families(), after);
}

/// 출력 묶음의 레이아웃과 쓴 폰트(패밀리, 굵기, 바이트 sha256).
type Bundle = (Vec<Option<TextLayout>>, Vec<(String, u16, Vec<u8>)>);

fn bundle(store: &FontStore, design: &Design) -> Bundle {
    let b = layout_bundle(store, design).expect("bundle");
    let fonts = b.fonts.iter().map(|f| {
        let sha = Sha256::digest(&*f.bytes).to_vec();
        (f.key.family.clone(), f.key.weight, sha)
    });
    (b.layouts, fonts.collect())
}

/// 시안 fixture 의 두 텍스트 요소가 `family` 를 쓴다.
fn design_with(family: &str) -> Design {
    let json = include_str!("../../../shared/fixtures/design/v1/basic.json");
    let mut design: serde_json::Value = serde_json::from_str(json).expect("json");
    for i in [2, 3] {
        design["elements"][i]["font"]["family"] = family.into();
    }
    serde_json::from_value(design).expect("design")
}

/// 목록 → 복사 직후 묶음은 원본이 있을 때 `direct` 를 직접 업로드한 묶음과 줄이 같고, 원본 `path` 를 지운 뒤에도
/// (같은 저장소·다시 연 저장소) 그대로다. 돌려주는 것은 (직접 업로드, 복사 직후) 묶음.
/// `layout_bundle` 은 `fonts_layout` 과 같은 검사·폰트 모으기·render layout 을 쓴다(T9.8).
fn copy_then_delete(fx: &Fixture, path: &Path, family: &str, direct: &[u8]) -> (Bundle, Bundle) {
    let up = TempDir::new(&format!("pcc-{family}-up"));
    let uploaded = FontStore::new(&up.0);
    uploaded.upload("u.otf", direct, false).expect("upload");
    let design = design_with(family);
    let before = bundle(&uploaded, &design);
    assert!(before.0.iter().flatten().all(|l| !l.fallback));
    assert!(!before.1.is_empty() && before.1.iter().all(|(f, ..)| f == family));

    let listed = visible(&fx.pcs.refresh(), &fx.store);
    let id = &listed
        .iter()
        .find(|f| f.family == family)
        .expect("listed")
        .id;
    assert_eq!(copy(&fx.pcs, &fx.store, id).expect("copy").status, "saved");
    let copied = bundle(&fx.store, &design);
    assert_eq!(copied.0, before.0);
    fs::remove_file(path).unwrap();
    assert_eq!(bundle(&fx.store, &design), copied);
    assert_eq!(bundle(&FontStore::new(&fx._data.0), &design), copied);
    (before, copied)
}

/// T20.3 처음 쓸 때 복사한 PC 폰트는 원본을 지워도 직접 업로드한 것과 같은 줄·같은 폰트 바이트.
#[test]
fn t20_3_copied_font_same_layout_and_bytes_after_source_deleted() {
    let fx = fixture("t203");
    let bytes = named("OtherSans1");
    let path = put(&fx.pc.0, "other.otf", &bytes);
    let (direct, copied) = copy_then_delete(&fx, &path, "OtherSans1", &bytes);
    assert_eq!(copied, direct);
}

/// T20.3 TTC face 하나: 그 face 단독 폰트를 직접 업로드한 것과 같은 줄, 원본을 지워도 같은 줄·같은 바이트.
/// 떼어 낸 face 는 테이블을 다시 짠 바이트라 직접 업로드한 바이트와는 sha256 이 다르다.
#[test]
fn t20_3_copied_ttc_face_same_layout_and_bytes_after_source_deleted() {
    let fx = fixture("t203-ttc");
    let face = named("TtcSecnd01");
    let path = put(&fx.pc.0, "pair.ttc", &ttc(&[&named("TtcFirst01"), &face]));
    copy_then_delete(&fx, &path, "TtcSecnd01", &face);
}
