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
    use popeditor_core::{normalize_template, ElementKind};

    use super::*;
    use crate::templates::check;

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
}
