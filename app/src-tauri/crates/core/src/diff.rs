//! 시안 변경 목록 — F7 변경 요약의 재료(nav-drafts/s5-structure.md 결정 4). 한국어 문구는 화면 `summary.ts` 가 만든다.
//! 요소는 id 로 짝짓는다 — 배열 순서(겹침 순서)만 바뀐 것은 변경이 아니다(겹침 순서 변경은 2단계).
//! `src`·`aiNote` 는 AI 가 못 바꾸므로 보지 않는다(F7-3).

use std::mem::discriminant;

use serde::Serialize;

use crate::{
    Align, Design, Element, ElementKind, Fit, FontRef, Geom, Role, ShapeProps, Stroke, TextProps,
};

/// 요소 하나의 바뀐 칸 하나. 수정된 요소의 `role` 은 수정 뒤 값.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DesignChange {
    pub id: String,
    pub role: Option<Role>,
    #[serde(flatten)]
    pub change: DesignChangeKind,
}

/// `kind` 태그 + 전(`from`)·후(`to`) 값.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DesignChangeKind {
    Add,
    Remove,
    Move {
        from: BoxPos,
        to: BoxPos,
    },
    Resize {
        from: BoxSize,
        to: BoxSize,
    },
    Rotate {
        from: f64,
        to: f64,
    },
    Text {
        from: String,
        to: String,
    },
    Font {
        from: FontRef,
        to: FontRef,
    },
    /// 글자 크기 px.
    Size {
        from: u32,
        to: u32,
    },
    /// 글자 색.
    Color {
        from: String,
        to: String,
    },
    Align {
        from: Align,
        to: Align,
    },
    LineHeight {
        from: f64,
        to: f64,
    },
    Fit {
        from: Fit,
        to: Fit,
    },
    Fill {
        from: Option<String>,
        to: Option<String>,
    },
    Stroke {
        from: Option<Stroke>,
        to: Option<Stroke>,
    },
    Radius {
        from: u32,
        to: u32,
    },
    /// path `d`.
    Path {
        from: String,
        to: String,
    },
}

/// 상자 왼쪽 위(회전 전).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BoxPos {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BoxSize {
    pub w: u32,
    pub h: u32,
}

use DesignChangeKind as K;

/// `before` 의 요소 순서대로 수정·삭제, 그 뒤 `after` 의 요소 순서대로 추가. 같으면 빈 목록.
pub fn summarize_diff(before: &Design, after: &Design) -> Vec<DesignChange> {
    let mut out = Vec::new();
    for b in &before.elements {
        match after.elements.iter().find(|a| a.id == b.id) {
            Some(a) => element_changes(b, a, &mut out),
            None => out.push(change(b, K::Remove)),
        }
    }
    let added = after
        .elements
        .iter()
        .filter(|a| before.elements.iter().all(|b| b.id != a.id));
    out.extend(added.map(|a| change(a, K::Add)));
    out
}

fn change(e: &Element, kind: DesignChangeKind) -> DesignChange {
    DesignChange {
        id: e.id.clone(),
        role: e.role.clone(),
        change: kind,
    }
}

fn element_changes(b: &Element, a: &Element, out: &mut Vec<DesignChange>) {
    let mut k = Vec::new();
    let (bp, ap) = (BoxPos { x: b.x, y: b.y }, BoxPos { x: a.x, y: a.y });
    push_if(&mut k, bp != ap, &bp, &ap, |from, to| K::Move { from, to });
    let (bs, as_) = (BoxSize { w: b.w, h: b.h }, BoxSize { w: a.w, h: a.h });
    push_if(&mut k, bs != as_, &bs, &as_, |from, to| K::Resize {
        from,
        to,
    });
    push_if(
        &mut k,
        b.rotation != a.rotation,
        &b.rotation,
        &a.rotation,
        |from, to| K::Rotate { from, to },
    );
    match (&b.kind, &a.kind) {
        (ElementKind::Text(bt), ElementKind::Text(at)) => text_changes(bt, at, &mut k),
        (ElementKind::Image(bi), ElementKind::Image(ai)) => {
            let changed = discriminant(&bi.fit) != discriminant(&ai.fit);
            push_if(&mut k, changed, &bi.fit, &ai.fit, |from, to| K::Fit {
                from,
                to,
            });
        }
        (ElementKind::Shape(bs), ElementKind::Shape(as_)) => shape_changes(bs, as_, &mut k),
        // 같은 id 로 종류가 바뀌는 수정은 apply_ops 에 없다 — 생기면 지우고 새로 넣은 것으로 본다.
        _ => k = vec![K::Remove, K::Add],
    }
    out.extend(k.into_iter().map(|kind| change(a, kind)));
}

fn text_changes(b: &TextProps, a: &TextProps, k: &mut Vec<DesignChangeKind>) {
    push_if(k, b.text != a.text, &b.text, &a.text, |from, to| K::Text {
        from,
        to,
    });
    let font = (&b.font.family, b.font.weight) != (&a.font.family, a.font.weight);
    push_if(k, font, &b.font, &a.font, |from, to| K::Font { from, to });
    push_if(k, b.size != a.size, &b.size, &a.size, |from, to| K::Size {
        from,
        to,
    });
    push_if(k, b.color != a.color, &b.color, &a.color, |from, to| {
        K::Color { from, to }
    });
    let align = discriminant(&b.align) != discriminant(&a.align);
    push_if(k, align, &b.align, &a.align, |from, to| K::Align {
        from,
        to,
    });
    let lh = b.line_height != a.line_height;
    push_if(k, lh, &b.line_height, &a.line_height, |from, to| {
        K::LineHeight { from, to }
    });
}

fn shape_changes(b: &ShapeProps, a: &ShapeProps, k: &mut Vec<DesignChangeKind>) {
    push_if(k, b.fill != a.fill, &b.fill, &a.fill, |from, to| K::Fill {
        from,
        to,
    });
    let key = |s: &Option<Stroke>| s.as_ref().map(|s| (s.color.clone(), s.width));
    let stroke = key(&b.stroke) != key(&a.stroke);
    push_if(k, stroke, &b.stroke, &a.stroke, |from, to| K::Stroke {
        from,
        to,
    });
    match (&b.geom, &a.geom) {
        (Geom::Rect { radius: br }, Geom::Rect { radius: ar }) => {
            push_if(k, br != ar, br, ar, |from, to| K::Radius { from, to });
        }
        (Geom::Path { d: bd }, Geom::Path { d: ad }) => {
            push_if(k, bd != ad, bd, ad, |from, to| K::Path { from, to });
        }
        // geom 종류 변경은 apply_ops 에 없다(사각형·타원·선끼리는 칸이 없음).
        _ => {}
    }
}

/// `changed` 면 `make(전, 후)` 를 넣는다.
fn push_if<T: Clone>(
    k: &mut Vec<DesignChangeKind>,
    changed: bool,
    from: &T,
    to: &T,
    make: fn(T, T) -> DesignChangeKind,
) {
    if changed {
        k.push(make(from.clone(), to.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const BASIC: &str = include_str!("../../../../shared/fixtures/design/v1/basic.json");
    const TITLE: usize = 2;
    const PRICE: usize = 3;

    fn design(edit: impl FnOnce(&mut Value)) -> Design {
        let mut v: Value = serde_json::from_str(BASIC).unwrap();
        edit(&mut v);
        serde_json::from_value(v).unwrap()
    }

    /// 기본 fixture 를 각각 고친 전·후의 변경 목록(화면에 나가는 JSON 모양).
    fn changes(before: impl FnOnce(&mut Value), after: impl FnOnce(&mut Value)) -> Value {
        serde_json::to_value(summarize_diff(&design(before), &design(after))).unwrap()
    }

    #[test]
    fn spec_example_title_size_and_price_color() {
        let got = changes(
            |v| {
                v["elements"][TITLE]["size"] = json!(72);
                v["elements"][PRICE]["color"] = json!("#111111");
            },
            |v| v["elements"][TITLE]["size"] = json!(96),
        );
        let want = json!([
            { "id": "a1b2c3d4", "role": "title", "kind": "size", "from": 72, "to": 96 },
            { "id": "c0ffee01", "role": "price", "kind": "color", "from": "#111111", "to": "#E60012" },
        ]);
        assert_eq!(got, want);
    }

    #[test]
    fn added_element_is_add_with_its_role() {
        let got = changes(
            |v| {
                v["elements"].as_array_mut().unwrap().remove(PRICE);
            },
            |_| {},
        );
        assert_eq!(
            got,
            json!([{ "id": "c0ffee01", "role": "price", "kind": "add" }])
        );
    }

    #[test]
    fn removed_element_without_role_is_remove_with_null_role() {
        let got = changes(
            |_| {},
            |v| {
                v["elements"].as_array_mut().unwrap().remove(4);
            },
        );
        assert_eq!(
            got,
            json!([{ "id": "deadbeef", "role": null, "kind": "remove" }])
        );
    }

    #[test]
    fn moved_element_has_both_positions() {
        let got = changes(|_| {}, |v| v["elements"][TITLE]["x"] = json!(120));
        let want = json!([{ "id": "a1b2c3d4", "role": "title", "kind": "move",
            "from": { "x": 90, "y": 200 }, "to": { "x": 120, "y": 200 } }]);
        assert_eq!(got, want);
    }

    #[test]
    fn text_change_has_both_texts() {
        let got = changes(|_| {}, |v| v["elements"][PRICE]["text"] = json!("19,900원"));
        let want = json!([{ "id": "c0ffee01", "role": "price", "kind": "text",
            "from": "29,900원", "to": "19,900원" }]);
        assert_eq!(got, want);
    }

    #[test]
    fn font_change_has_both_fonts() {
        let got = changes(
            |_| {},
            |v| v["elements"][TITLE]["font"]["weight"] = json!(400),
        );
        let want = json!([{ "id": "a1b2c3d4", "role": "title", "kind": "font",
            "from": { "family": "Pretendard", "weight": 700 },
            "to": { "family": "Pretendard", "weight": 400 } }]);
        assert_eq!(got, want);
    }

    #[test]
    fn same_design_has_no_changes() {
        let d = design(|_| {});
        assert!(summarize_diff(&d, &d.clone()).is_empty());
    }

    #[test]
    fn reordered_elements_are_not_a_change() {
        let got = changes(|_| {}, |v| v["elements"].as_array_mut().unwrap().reverse());
        assert_eq!(got, json!([]));
    }

    #[test]
    fn ai_note_change_is_not_listed() {
        let got = changes(
            |_| {},
            |v| v["elements"][0]["aiNote"] = json!("빨간 운동화"),
        );
        assert_eq!(got, json!([]));
    }
}
