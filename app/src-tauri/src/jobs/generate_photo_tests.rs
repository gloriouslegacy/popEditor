// jobs generate 사진 첨부 테스트(generate.rs 의 `mod photo_tests`, spec F5 출력·T5.13 백엔드 부분):
// 이미지 첨부(참고 PDF 제외)가 있으면 자동 배정은 사진 자리 템플릿만, 사진 자리 없는 템플릿이면 AI 가 넣은 사진을 남긴다.
use super::tests::{designs, preset, request, Env};
use super::*;
use crate::ai::Login;
use popeditor_core::{Element, ElementKind};
use serde_json::Value;
use std::cell::RefCell;

const BUILTIN: &str = include_str!("../../resources/templates/builtin.json");
/// 기본 세로 템플릿 중 사진 자리(role logo 가 아닌 이미지 자리)가 있는 것.
const PHOTO_PORTRAIT: [&str; 2] = ["builtin-sale-portrait", "builtin-new-portrait"];

fn template(id: &str) -> Template {
    let all: Vec<Template> = serde_json::from_str(BUILTIN).unwrap();
    all.into_iter().find(|t| t.id == id).unwrap()
}

/// 800×600 png 첨부. PDF 첫 페이지 그림도 png 키로 오고 원래 이름만 `.pdf` 다.
fn attached(name: &str, c: char) -> Attached {
    Attached {
        key: format!("{}.png", c.to_string().repeat(64)),
        info: AssetInfo {
            name: name.to_owned(),
            mime: "image/png".into(),
            w: 800,
            h: 600,
        },
        source: PathBuf::from("unused.png"),
        ext: ImageExt::Png,
    }
}

/// 지시를 따른 AI: 뼈대를 채우고 사진 자리에 첨부 `n` 번을, 사진 자리가 없으면 첨부 `n` 번 image 요소를 하나 더한다.
fn with_photo(stdin: &str, count: usize, n: usize) -> String {
    let mut wire: Value = serde_json::from_str(&designs(stdin, count, None)).unwrap();
    for d in wire["designs"].as_array_mut().unwrap() {
        let elements = d["elements"].as_array_mut().unwrap();
        let mut slots = elements
            .iter_mut()
            .filter(|e| e["kind"] == "image" && e["role"] != "logo")
            .peekable();
        if slots.peek().is_none() {
            let photo = serde_json::json!({ "kind": "image", "role": "product", "x": 300, "y": 700,
                "w": 480, "h": 480, "rotation": 0, "attachment": n, "fit": "cover" });
            elements.push(photo);
        } else {
            slots.for_each(|e| e["attachment"] = n.into());
        }
    }
    wire.to_string()
}

/// 생성 결과와 받은 stdin.
fn go(req: Request, n: usize) -> (Generated, String) {
    let env = Env::new(Login::LoggedIn);
    let stdin = RefCell::new(String::new());
    let count = req.count;
    let run = |input: &RunInput| {
        stdin.replace(input.stdin.clone());
        Ok(with_photo(&input.stdin, count, n))
    };
    let g = generate(req, &env.p(), &run, &mut |_| {});
    (g.expect("generated"), stdin.into_inner())
}

fn has_image(d: &Design, key: &str) -> bool {
    let src = |e: &Element| match &e.kind {
        ElementKind::Image(i) => i.src.as_deref() == Some(key),
        _ => false,
    };
    d.elements.iter().any(src)
}

#[test]
fn t5_13_auto_assigns_photo_templates_and_every_design_has_the_photo() {
    let p = preset();
    let photo = [attached("상품.png", 'a')];
    let req = Request {
        attachments: &photo,
        ..request(&p)
    };
    let (g, stdin) = go(req, 1);
    assert_eq!(g.designs.len(), 3);
    for v in &g.designs {
        assert!(
            PHOTO_PORTRAIT.contains(&&*v.template_id),
            "{}",
            v.template_id
        );
        assert!(has_image(&v.design, &photo[0].key), "{}", v.template_id);
    }
    assert!(stdin.contains("사진 자리에 첨부 사진을 반드시 넣는다"));
}

#[test]
fn t5_13_chosen_template_without_photo_slot_keeps_the_photo() {
    let p = preset();
    // 첫 첨부가 참고 PDF 면 첫 사진은 2번이다.
    let files = [attached("참고.pdf", 'b'), attached("상품.png", 'a')];
    let req = Request {
        chosen: Some(template("builtin-event-portrait")),
        attachments: &files,
        count: 2,
        ..request(&p)
    };
    let (g, stdin) = go(req, 2);
    assert_eq!(g.designs.len(), 2);
    for v in &g.designs {
        assert!(has_image(&v.design, &files[1].key), "{}", v.template_id);
    }
    assert!(stdin.contains("첨부 2번 사진을 image 요소 하나로 넣는다"));
}

#[test]
fn t5_13_pdf_only_attachment_keeps_the_old_rules() {
    let p = preset();
    let pdf = [attached("참고.pdf", 'b')];
    let req = Request {
        attachments: &pdf,
        ..request(&p)
    };
    let (g, stdin) = go(req, 1);
    let ids: std::collections::BTreeSet<_> = g.designs.iter().map(|v| &v.template_id).collect();
    assert_eq!(ids.len(), 3, "{ids:?}");
    assert!(!stdin.contains("- 사진:"));
}
