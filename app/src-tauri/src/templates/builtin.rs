// templates::builtin: 앱에 박힌 기본 템플릿 10종(명세 F4). 데이터는 `resources/templates/builtin.json` 한 파일(세로 5 → 가로 5, 목록 순서).
use popeditor_core::Template;

const JSON: &str = include_str!("../../resources/templates/builtin.json");
const ID_PREFIX: &str = "builtin-";

/// 기본 10종(파일 순서). 부를 때마다 읽는다(수십 KB).
pub(super) fn all() -> Vec<Template> {
    // 빌드에 박힌 고정 데이터라 실패는 런타임 입력이 아니라 빌드 결함 — 테스트가 막는다.
    serde_json::from_str(JSON).expect("embedded builtin.json must be a Template array")
}

/// 기본 템플릿 id 자리(수정·삭제 거부). 내 템플릿 id(16 hex)와 겹치지 않는다.
pub(super) fn is_builtin(id: &str) -> bool {
    id.starts_with(ID_PREFIX)
}

#[cfg(test)]
mod tests {
    use popeditor_core::{
        apply_brand, conform, fit_to, normalize_template, validate_design, ElementKind, LogoAnchor,
        Role,
    };

    use super::*;
    use crate::templates::{check, frame};

    /// 내장 폰트(fonts::builtin)의 패밀리·굵기.
    const FONTS: [(&str, u16); 6] = [
        ("Pretendard", 400),
        ("Pretendard", 500),
        ("Pretendard", 700),
        ("Pretendard", 900),
        ("Noto Sans KR", 400),
        ("Noto Sans KR", 700),
    ];

    #[test]
    fn t4_1_five_kinds_in_both_orientations() {
        let got: Vec<_> = all()
            .into_iter()
            .map(|t| (t.id, t.design.canvas.w, t.design.canvas.h))
            .collect();
        let want: Vec<_> = [("portrait", 1080, 1920), ("landscape", 1920, 1080)]
            .into_iter()
            .flat_map(|(dir, w, h)| {
                ["sale", "new", "event", "floor", "brand"]
                    .map(|kind| (format!("builtin-{kind}-{dir}"), w, h))
            })
            .collect();
        assert_eq!(got, want);
        assert!(got.iter().all(|(id, ..)| is_builtin(id)));
    }

    /// 이름은 화면이 그 언어로 그리는 문구 키(F14 Q5). en 이 ko 로 대체되지 않게 두 카탈로그를 따로 본다.
    #[test]
    fn names_are_keys_in_both_catalogs() {
        let catalogs = [
            include_str!("../../../shared/messages.ko.json"),
            include_str!("../../../shared/messages.en.json"),
        ]
        .map(|json| serde_json::from_str::<serde_json::Map<_, _>>(json).unwrap());
        for t in all() {
            let key = format!("L_TPL_{}", t.id.replace('-', "_").to_uppercase());
            assert_eq!(t.name, key);
            assert!(catalogs.iter().all(|c| c.contains_key(&key)), "{key}");
        }
    }

    #[test]
    fn t4_1_all_are_normalized_valid_and_self_contained() {
        for mut t in all() {
            let name = t.name.clone();
            normalize_template(&mut t);
            assert_eq!((t.v, t.design.v, &t.name), (1, 1, &name));
            check(&t).unwrap_or_else(|e| panic!("{name}: {}", e.for_log()));
            for el in &t.design.elements {
                match &el.kind {
                    ElementKind::Text(x) => {
                        let font = (x.font.family.as_str(), x.font.weight);
                        assert!(FONTS.contains(&font), "{name} {} {font:?}", el.id);
                    }
                    ElementKind::Image(i) => assert_eq!(i.src, None, "{name} {}", el.id),
                    ElementKind::Shape(_) => {}
                }
            }
        }
    }

    /// AI 가 템플릿 자리를 그대로 채운 시안(사진 자리는 첨부, 로고 자리는 빈 채)이 생성 흐름을 통과한다.
    #[test]
    fn t5_9_all_survive_fit_brand_conform_and_validate() {
        let key = |c: &str| format!("{}.png", c.repeat(64));
        let fitted = |i: usize, w, h| fit_to(all().remove(i).design, w, h);
        for (i, t) in all().into_iter().enumerate() {
            for (w, h) in [(1080, 1920), (1920, 1080), (1000, 1000), (16, 16384)] {
                let mut preset = frame(&t);
                (preset.w, preset.h) = (w, h);
                preset.brand.logos = vec![key("b")];
                preset.logo_anchor = LogoAnchor::Br;
                let mut design = fitted(i, w, h);
                for el in &mut design.elements {
                    match &mut el.kind {
                        ElementKind::Image(x) if !matches!(el.role, Some(Role::Logo)) => {
                            x.src = Some(key("a"));
                        }
                        _ => {}
                    }
                }
                let (name, count) = (format!("{} {w}x{h}", t.name), design.elements.len());
                let (out, dropped) =
                    conform(apply_brand(design, &preset), &fitted(i, w, h), &preset)
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(validate_design(&out, &preset), vec![], "{name}");
                // 빈 로고 자리 하나가 빠지고 고정 위치 로고 하나가 맨 위에 온다.
                assert_eq!((out.elements.len(), dropped), (count, 1), "{name}");
                let logo = out.elements.last().unwrap();
                let end = (logo.x + logo.w as i32, logo.y + logo.h as i32);
                assert_eq!(end, (w as i32, h as i32), "{name}");
                assert!(matches!(&logo.kind, ElementKind::Image(x) if x.src == Some(key("b"))));
            }
        }
    }
}
