// jobs generate 의 응답 정규화(spec F5·F6): from_ai → apply_brand → conform → validate_design → 경고.
// 한 안이 실패하면 그 안만 버리고, 일부 성공이면 버린 안마다 WARN 한 줄(자동 복구, D6-1).
use popeditor_core::{
    apply_brand, conform, design_warnings, extract_json, from_ai, parse_wire, validate_design,
    AiFixes, Design, WireDesign,
};

use super::{Plan, Request, Variant};

pub(super) type Normalized = Result<(Vec<Variant>, String), BadResponse>;

/// 형식 오류의 단계와 사유(로그 전용, 응답 내용 없음).
pub(super) struct BadResponse(pub &'static str, pub String);

/// 응답 → 시안들과 고친 수 로그 칸. 요청 수까지만 받고(넘으면 앞에서 자름) 한 안이 실패하면 그 안만 버린다.
/// 남은 것이 없으면 형식 오류.
pub(super) fn normalize(payload: &str, plan: &Plan, req: &Request) -> Normalized {
    let wire = extract_json(payload).and_then(parse_wire);
    let wire = wire.map_err(|e| BadResponse(e.stage(), e.to_string()))?;
    let (mut designs, mut fixes, mut dropped) = (Vec::new(), AiFixes::default(), Vec::new());
    for (k, (draft, &i)) in wire.designs.iter().zip(&plan.slots).enumerate() {
        let template = &plan.templates[i];
        match one(draft, &template.design, req, &mut fixes) {
            Ok(design) => designs.push(Variant {
                warnings: design_warnings(&design, req.preset),
                design,
                template_id: template.id.clone(),
                template_name: template.name.clone(),
                image_as_text: plan.image_as_text,
            }),
            Err(reason) => dropped.push((k + 1, reason)),
        }
    }
    if designs.is_empty() {
        let first = dropped.into_iter().next().map(|(_, reason)| reason);
        let reason = first.unwrap_or("no designs".into());
        return Err(BadResponse("normalize", reason));
    }
    // 사유는 core 오류의 고정 문구(개수·필드 이름)뿐이고 응답 원문은 없다.
    for (k, reason) in dropped {
        log::warn!(target: "jobs", "job={:?} design={k} dropped reason={reason:?}", req.job);
    }
    let f = fixes;
    let (d, c, r, t) = (f.dropped, f.clamped, f.recolored, f.truncated);
    let text = format!("dropped={d} clamped={c} recolored={r} truncated={t}");
    Ok((designs, text))
}

/// 초안 하나 → 검증된 시안. 성공한 안의 고친 수를 `fixes` 에 더한다(conform 이 버린 요소는 dropped).
fn one(
    draft: &WireDesign,
    template: &Design,
    req: &Request,
    fixes: &mut AiFixes,
) -> Result<Design, String> {
    let (preset, id_seed) = (req.preset, (req.seed >> 32) as u32);
    let keys: Vec<String> = req.attachments.iter().map(|a| a.key.clone()).collect();
    let (design, f) = from_ai(draft, preset, &keys, id_seed).map_err(|e| e.to_string())?;
    let conformed = conform(apply_brand(design, preset), template, preset);
    let (design, dropped) = conformed.map_err(|e| e.to_string())?;
    if let Some(bad) = validate_design(&design, preset).first() {
        return Err(format!("invalid {}:{:?}", bad.field, bad.kind));
    }
    fixes.dropped += f.dropped + dropped;
    fixes.clamped += f.clamped;
    fixes.recolored += f.recolored;
    fixes.truncated += f.truncated;
    Ok(design)
}
