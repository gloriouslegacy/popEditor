//! AI 대화 수정(F7) 적용 — design-format.md F5 정책 표 · F6(path 의 w·h 는 상자만, d 불변) · F7-3(AI 는 `aiNote` 를 못 바꿈).
//! 값 변환은 생성 응답과 같은 [`Normalizer`] 규칙이다. 순수 함수 — 새 ID 시드는 호출부가 준다.

use crate::edit_wire::{WireAdd, WireOp, WireOps, WireProps};
use crate::from_ai::{known, path_d, rotation, Normalizer, SHAPE_COLOR, TEXT_COLOR};
use crate::validate_design::design_limits;
use crate::{AiFixes, Design, Element, ElementKind, Geom, Preset, ShapeProps, Stroke, TextProps};

/// 적용 결과 개수. 호출부(jobs)가 로그 한 줄과 `일부 변경을 적용하지 못했습니다` 판단에 쓴다.
#[derive(Debug, Default, PartialEq)]
pub struct OpsApplied {
    /// 대상을 찾아 실행한 op. set 은 고친 칸이 없어도(모두 null·무시) 센다.
    pub applied: usize,
    /// 건너뛴 op — 없는 id 의 set·remove·add `above`, 버린 새 요소(모르는 kind·geom, 첨부·로고 번호 범위 밖,
    /// path `d` 길이 초과·허용 밖 글자), `elementsMax` 를 넘기는 add.
    pub skipped: usize,
    /// 고친 값(clamp·기본색·자름). 버린 새 요소는 `dropped` 가 아니라 `skipped` 에 센다.
    pub fixes: AiFixes,
}

/// `ops` 를 순서대로 적용한다. `attachments` 는 add 의 첨부 번호(1부터)가 가리킬 자산 키,
/// `id_seed` 는 호출부가 만든 난수 — 새 요소 ID 는 여기서부터 하나씩 늘리며 시안에 없는 값을 쓴다.
/// set 은 그 요소 종류에 있는 칸만 고치고, 칸 값의 타입이 틀리면(문자열 칸에 숫자·객체·배열 등) 그 칸만 무시한다.
/// 입력 시안이 `validate_design` 을 통과했으면 결과도 통과한다.
pub fn apply_ops(
    mut design: Design,
    ops: &WireOps,
    preset: &Preset,
    attachments: &[String],
    id_seed: u32,
) -> (Design, OpsApplied) {
    let mut n = Normalizer::new(preset, attachments);
    let mut next_id = id_seed;
    let mut skipped = 0;
    let elements = &mut design.elements;
    for op in &ops.ops {
        let done = match op {
            WireOp::Set(s) => {
                let target = elements.iter_mut().find(|e| e.id == s.id);
                target.map(|e| set(&mut n, e, &s.props)).is_some()
            }
            WireOp::Add(a) => add(&mut n, elements, a, &mut next_id),
            WireOp::Remove(r) => {
                let before = elements.len();
                elements.retain(|e| e.id != r.id);
                elements.len() < before
            }
        };
        skipped += usize::from(!done);
    }
    let counts = OpsApplied {
        applied: ops.ops.len() - skipped,
        skipped,
        fixes: n.fixes,
    };
    (design, counts)
}

fn set(n: &mut Normalizer, e: &mut Element, p: &WireProps) {
    if let Some(v) = p.x.as_f64() {
        e.x = n.position(v);
    }
    if let Some(v) = p.y.as_f64() {
        e.y = n.position(v);
    }
    // path 도 상자만 바뀌고 d 는 그대로다(design-format F6).
    if let Some(v) = p.w.as_f64() {
        e.w = n.length(v);
    }
    if let Some(v) = p.h.as_f64() {
        e.h = n.length(v);
    }
    if let Some(v) = p.rotation.as_f64() {
        e.rotation = rotation(v);
    }
    match &mut e.kind {
        ElementKind::Text(t) => set_text(n, t, p),
        // `aiNote` 는 WireProps 에 없어 기존 설명이 그대로 남는다.
        ElementKind::Image(i) => {
            if let Some(fit) = known(&p.fit) {
                i.fit = fit;
            }
        }
        ElementKind::Shape(s) => set_shape(n, s, p),
    }
}

fn set_text(n: &mut Normalizer, t: &mut TextProps, p: &WireProps) {
    if let Some(s) = p.text.as_str() {
        t.text = n.text_chars(s);
    }
    if let Some(v) = p.size.as_f64() {
        t.size = n.text_size(v);
    }
    if p.color.is_string() {
        t.color = n.color(&p.color, TEXT_COLOR);
    }
    if let Some(align) = known(&p.align) {
        t.align = align;
    }
    if let Some(v) = p.line_height.as_f64() {
        t.line_height = n.line_height(v);
    }
}

/// `stroke` 문자열은 선 색(없던 선이면 굵기 1로 만든다), `strokeWidth` 는 있는 선의 굵기만 바꾼다.
fn set_shape(n: &mut Normalizer, s: &mut ShapeProps, p: &WireProps) {
    if p.fill.is_string() {
        s.fill = Some(n.color(&p.fill, SHAPE_COLOR));
    }
    if p.stroke.is_string() {
        let color = n.color(&p.stroke, SHAPE_COLOR);
        let width = s.stroke.as_ref().map_or(1, |k| k.width);
        s.stroke = Some(Stroke { color, width });
    }
    if let (Some(v), Some(k)) = (p.stroke_width.as_f64(), s.stroke.as_mut()) {
        k.width = n.length(v);
    }
    match (&mut s.geom, p.radius.as_f64(), path_d(&p.d)) {
        (Geom::Rect { radius }, Some(v), _) => *radius = n.radius(v),
        // 길이 초과·허용 밖 글자면 그 칸만 무시(생성 응답이면 요소를 버리는 경우, F5).
        (Geom::Path { d }, _, Some(new)) => *d = new,
        _ => {}
    }
}

/// false = 건너뜀. 생성 응답과 같은 요소 변환이라 첨부·로고 번호가 범위 밖이면 버린다.
fn add(n: &mut Normalizer, elements: &mut Vec<Element>, a: &WireAdd, next_id: &mut u32) -> bool {
    if elements.len() >= design_limits().elements_max {
        return false;
    }
    let at = match &a.above {
        None => elements.len(),
        Some(id) => match elements.iter().position(|e| &e.id == id) {
            Some(i) => i + 1,
            None => return false,
        },
    };
    let id = loop {
        let id = format!("{:08x}", *next_id);
        *next_id = next_id.wrapping_add(1);
        // 요소 수가 elementsMax 아래라 빈 값이 반드시 있다.
        if elements.iter().all(|e| e.id != id) {
            break id;
        }
    };
    let Some(e) = n.element(&a.element, id) else {
        return false;
    };
    elements.insert(at, e);
    true
}

#[cfg(test)]
#[path = "apply_ops_tests.rs"]
mod tests;
