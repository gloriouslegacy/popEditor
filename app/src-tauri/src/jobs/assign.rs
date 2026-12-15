// jobs generate 의 템플릿 배정(spec F5 출력): 후보를 pick 으로 배정하고 프리셋 크기에 맞춘다.
// 사진 첨부(참고 PDF 제외)가 있으면 자동 배정은 사진 자리 템플릿만, 사진 자리 없는 템플릿은 conform 용 빈 사진 자리 하나.
use popeditor_core::{fit_to, Element, ElementKind, Fit, ImageProps, Template};

use super::Request;
use crate::error::{AppError, ErrorCode};
use crate::jobs::pick::{self, Candidate};
use crate::jobs::prompt::has_photo_slot;

/// 후보 템플릿 전부(시안을 프리셋 크기에 맞춤)와 시안마다 배정한 번호. 직접 선택이면 모두 그 템플릿.
/// `photos`(사진 첨부 있음)면 자동 배정은 사진 자리 있는 템플릿만(없으면 전부, pick).
pub(super) fn assign(
    req: &mut Request,
    photos: bool,
) -> Result<(Vec<Template>, Vec<usize>), AppError> {
    let none = || AppError::new(ErrorCode::Required, &[("field", "L_FIELD_TEMPLATE")]);
    let chosen = req.chosen.as_ref().map(|t| t.id.clone());
    let pool = req.chosen.take().into_iter();
    let pool: Vec<Template> = pool.chain(std::mem::take(&mut req.templates)).collect();
    let candidates: Vec<_> = pool
        .iter()
        .map(|t| Candidate {
            id: &t.id,
            width: t.design.canvas.w,
            height: t.design.canvas.h,
            photo: has_photo_slot(&t.design),
        })
        .collect();
    let (w, h) = (req.preset.w, req.preset.h);
    let (count, seed) = (req.count, req.seed);
    let picked = pick::assign((w, h), &candidates, count, chosen.as_deref(), seed, photos);
    let slot = |id: &&str| pool.iter().position(|t| t.id == *id);
    let slots = picked.and_then(|a| a.ids.iter().map(slot).collect());
    let slots = slots.ok_or_else(none)?;
    let fit = |t: Template| Template {
        design: fit_to(t.design, w, h),
        ..t
    };
    Ok((pool.into_iter().map(fit).collect(), slots))
}

/// 사진 첨부가 있을 때 사진 자리 없는 템플릿에 conform 용 빈 사진 자리 하나를 더한다. 프롬프트 지시로 AI 가 넣은 첫 사진을
/// conform 이 자리 수 0 으로 버리지 않게(spec F5). 프롬프트를 만든 뒤에 불러 AI 가 받은 뼈대는 그대로다.
pub(super) fn add_photo_slot(templates: &mut [Template]) {
    for t in templates.iter_mut().filter(|t| !has_photo_slot(&t.design)) {
        t.design.elements.push(Element {
            id: String::new(),
            role: None,
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            rotation: 0.0,
            kind: ElementKind::Image(ImageProps {
                src: None,
                fit: Fit::Cover,
                ai_note: None,
            }),
        });
    }
}
