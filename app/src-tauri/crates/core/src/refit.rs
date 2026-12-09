//! 균일 맞춤 — spec F10 "해상도가 바뀌는 재적용"(2026-12-04 사용자 확정). 순수 함수.
//! 남는 영역은 `canvas.background`(캔버스 전체를 칠한다, design-format F2)가 채우므로 요소를 만들지 않는다.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::design::{Design, Element, ElementKind, Geom};

/// 컴파일 때 넣는다(파일 I/O 아님). 칸은 validate_design.rs `DesignLimits` 의 일부와 같다.
const LIMITS_JSON: &str = include_str!("../../../../shared/limits.json");

/// `limits.json` 의 결과 clamp 범위·path 길이 상한(camelCase).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    element_pos_min_px: i32,
    element_pos_max_px: i32,
    element_size_min_px: u32,
    element_size_max_px: u32,
    text_size_min_px: u32,
    text_size_max_px: u32,
    path_d_max_chars: usize,
}

fn limits() -> &'static Limits {
    static LIMITS: OnceLock<Limits> = OnceLock::new();
    LIMITS.get_or_init(|| {
        serde_json::from_str(LIMITS_JSON).expect("embedded limits.json must match refit Limits")
    })
}

/// 비율 s = min(새W/옛W, 새H/옛H) 로 위치·크기·글자 크기·선 굵기·모서리 반지름·path 좌표를 곱하고
/// 전체를 새 캔버스 가운데로 옮긴다. 회전·색·줄 간격은 그대로. 정수 칸은 반올림(0.5 는 0 에서 먼 쪽)한 뒤
/// limits.json 범위로 clamp. 같은 크기면 입력 그대로다.
/// 옛 캔버스 크기는 검증을 거친 값(≥ presetSizeMinPx)이라 0 이 아니다.
pub fn refit(mut design: Design, new_w: u32, new_h: u32) -> Design {
    if (new_w, new_h) == (design.canvas.w, design.canvas.h) {
        return design;
    }
    let (old_w, old_h) = (f64::from(design.canvas.w), f64::from(design.canvas.h));
    let (nw, nh) = (f64::from(new_w), f64::from(new_h));
    let s = (nw / old_w).min(nh / old_h);
    let (ox, oy) = ((nw - old_w * s) / 2.0, (nh - old_h * s) / 2.0);
    for el in &mut design.elements {
        scale_element(el, (s, s), (ox, oy));
    }
    design.canvas.w = new_w;
    design.canvas.h = new_h;
    design
}

/// 상자·path 좌표는 축별 비율 (sx, sy), 글자 크기·선 굵기·모서리 반지름은 작은 비율. 그 뒤 (ox, oy) 만큼 옮긴다.
pub(crate) fn scale_element(el: &mut Element, (sx, sy): (f64, f64), (ox, oy): (f64, f64)) {
    let l = limits();
    let s = sx.min(sy);
    let (pos_min, pos_max) = (
        f64::from(l.element_pos_min_px),
        f64::from(l.element_pos_max_px),
    );
    let size = |v: u32, s: f64| scaled(v, s).clamp(l.element_size_min_px, l.element_size_max_px);
    el.x = (f64::from(el.x) * sx + ox).round().clamp(pos_min, pos_max) as i32;
    el.y = (f64::from(el.y) * sy + oy).round().clamp(pos_min, pos_max) as i32;
    el.w = size(el.w, sx);
    el.h = size(el.h, sy);
    match &mut el.kind {
        ElementKind::Text(t) => {
            t.size = scaled(t.size, s).clamp(l.text_size_min_px, l.text_size_max_px)
        }
        ElementKind::Image(_) => {}
        ElementKind::Shape(sh) => {
            match &mut sh.geom {
                Geom::Rect { radius } => *radius = scaled(*radius, s),
                // 파싱 실패·길이 초과면 원본 유지.
                Geom::Path { d } => {
                    if let Some(new_d) = scale_path(d, sx, sy) {
                        *d = new_d;
                    }
                }
                Geom::Ellipse | Geom::Line => {}
            }
            if let Some(st) = &mut sh.stroke {
                // 0 은 0, 그 밖은 1 이상.
                st.width = scaled(st.width, s).max(st.width.min(1));
            }
        }
    }
}

fn scaled(v: u32, s: f64) -> u32 {
    (f64::from(v) * s).round() as u32
}

/// path `d`(요소 상자 기준 px 좌표, design-format F2)의 숫자에 축별로 sx·sy 를 곱한다. 호(A/a)의 회전 각·두 플래그는
/// 그대로. 숫자는 소수 3자리로 반올림해 끝 0 없이 쓴다. 모르는 명령·숫자 형식·유한하지 않은 값·
/// 길이 초과면 None(호출부가 원본 유지).
/// shortcut: sx ≠ sy 면 회전 각이 0 이 아닌 호는 모양이 근사값(끝점은 맞음), 기울인 호를 쓰는 템플릿이 생기면 다시 본다.
fn scale_path(d: &str, sx: f64, sy: f64) -> Option<String> {
    let b = d.as_bytes();
    let (mut i, mut k, mut cmd, mut out) = (0, 0, None, String::new());
    while let Some(&c) = b.get(i) {
        if c.is_ascii_whitespace() || c == b',' {
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            arity(c)?;
            out.push(char::from(c));
            (cmd, k, i) = (Some(c), 0, i + 1);
            continue;
        }
        let c0 = cmd?;
        let n = arity(c0).filter(|&n| n > 0)?;
        let (arc, at) = (c0.eq_ignore_ascii_case(&b'a'), k % n);
        if !out.ends_with(|ch: char| ch.is_ascii_alphabetic()) {
            out.push(' ');
        }
        if arc && (at == 3 || at == 4) {
            // large-arc·sweep 플래그는 한 글자 0/1(뒤 숫자와 붙어 있을 수 있다).
            if c != b'0' && c != b'1' {
                return None;
            }
            out.push(char::from(c));
            i += 1;
        } else {
            let (v, used) = number(b.get(i..)?)?;
            i += used;
            let v = match (c0.to_ascii_uppercase(), at) {
                (b'A', 2) => v,
                (b'V', _) | (b'A', 1 | 6) => v * sy,
                (b'A', _) => v * sx,
                _ => v * if at % 2 == 0 { sx } else { sy },
            };
            let r = (v * 1000.0).round() / 1000.0;
            if !r.is_finite() {
                return None;
            }
            // + 0.0 은 -0 을 0 으로 바꾼다.
            out.push_str(&(r + 0.0).to_string());
        }
        k += 1;
    }
    // 출력은 ASCII 라 바이트 수 = 글자 수.
    (out.len() <= limits().path_d_max_chars).then_some(out)
}

/// 명령 하나가 한 묶음으로 받는 인자 수. 모르는 글자면 None.
fn arity(c: u8) -> Option<usize> {
    Some(match c.to_ascii_uppercase() {
        b'Z' => 0,
        b'H' | b'V' => 1,
        b'M' | b'L' | b'T' => 2,
        b'S' | b'Q' => 4,
        b'C' => 6,
        b'A' => 7,
        _ => return None,
    })
}

/// 맨 앞 SVG 숫자 하나(부호·소수점·지수). 값과 읽은 바이트 수. `10-5`·`.5.5` 는 첫 숫자에서 멈춘다.
fn number(b: &[u8]) -> Option<(f64, usize)> {
    let digits = |j: usize| {
        b.get(j..)
            .map_or(0, |r| r.iter().take_while(|c| c.is_ascii_digit()).count())
    };
    let mut j = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let int = digits(j);
    j += int;
    let mut frac = 0;
    if b.get(j) == Some(&b'.') {
        frac = digits(j + 1);
        j += 1 + frac;
    }
    if int + frac == 0 {
        return None;
    }
    if matches!(b.get(j), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(b.get(j + 1), Some(b'+' | b'-')));
        let exp = digits(j + 1 + sign);
        if exp > 0 {
            j += 1 + sign + exp;
        }
    }
    let v = std::str::from_utf8(b.get(..j)?).ok()?.parse().ok()?;
    Some((v, j))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn design(w: u32, h: u32, elements: Value) -> Design {
        serde_json::from_value(json!({
            "v": 1, "canvas": { "w": w, "h": h, "background": "#123456" }, "elements": elements
        }))
        .unwrap()
    }

    fn text(x: i32, y: i32, w: u32, h: u32, size: u32) -> Value {
        json!({ "id": "a1b2c3d4", "kind": "text", "role": "title", "x": x, "y": y, "w": w, "h": h,
            "rotation": 30.5, "text": "봄", "font": { "family": "Pretendard", "weight": 700 },
            "size": size, "color": "#111111", "align": "center", "lineHeight": 1.5 })
    }

    fn text_box(d: &Design) -> (i32, i32, u32, u32, u32) {
        let el = &d.elements[0];
        let ElementKind::Text(t) = &el.kind else {
            panic!("text 요소가 아님")
        };
        (el.x, el.y, el.w, el.h, t.size)
    }

    #[test]
    fn same_size_is_identity() {
        let shape = json!({ "id": "00000001", "kind": "shape", "geom": "rect", "radius": 7,
            "x": -3, "y": 5, "w": 9, "h": 11, "rotation": 45, "fill": "#E60012",
            "stroke": { "color": "#000000", "width": 3 } });
        let input = design(1080, 1920, json!([text(90, 200, 900, 121, 96), shape]));
        let before = serde_json::to_value(&input).unwrap();
        let after = serde_json::to_value(refit(input, 1080, 1920)).unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn table_scale_center_round_and_floor() {
        // (옛 캔버스, 새 캔버스, 요소 (x,y,w,h,size), 기대값)
        let cases = [
            // 좁아짐: s=0.5, 세로 남음 → oy=250. 50.5→51, 20.5→21(0 에서 먼 쪽)
            (
                (1000, 1000),
                (500, 1000),
                (100, 200, 300, 101, 41),
                (50, 350, 150, 51, 21),
            ),
            // 낮아짐: s=0.5, 가로 남음 → ox=250
            (
                (1000, 1000),
                (1000, 500),
                (100, 200, 300, 100, 40),
                (300, 100, 150, 50, 20),
            ),
            // 커짐: s=min(2,4)=2, oy=(2000-1000)/2=500
            (
                (1000, 500),
                (2000, 2000),
                (10, 20, 30, 40, 50),
                (20, 540, 60, 80, 100),
            ),
            // 방향 바뀜: s=0.5625, ox=(1920-607.5)/2=656.25
            (
                (1080, 1920),
                (1920, 1080),
                (90, 200, 900, 120, 96),
                (707, 113, 506, 68, 54),
            ),
            // 하한: 0 으로 줄어드는 길이·글자 크기는 1
            (
                (1000, 1000),
                (16, 16),
                (100, 100, 10, 10, 20),
                (2, 2, 1, 1, 1),
            ),
            // 음수 위치: -100*0.5=-50, -0.5 는 -1(0 에서 먼 쪽)
            (
                (1000, 1000),
                (500, 500),
                (-100, -1, 4, 4, 4),
                (-50, -1, 2, 2, 2),
            ),
        ];
        for (i, ((ow, oh), (nw, nh), (x, y, w, h, size), want)) in cases.into_iter().enumerate() {
            let out = refit(design(ow, oh, json!([text(x, y, w, h, size)])), nw, nh);
            assert_eq!(text_box(&out), want, "case {i}");
            assert_eq!((out.canvas.w, out.canvas.h), (nw, nh), "case {i}");
        }
    }

    fn shape(width: u32) -> Value {
        json!({ "id": "00000002", "kind": "shape", "geom": "rect", "radius": 9,
            "x": 0, "y": 0, "w": 100, "h": 100, "rotation": 12.25, "fill": "#E60012",
            "stroke": { "color": "#000000", "width": width } })
    }

    #[test]
    fn keeps_rotation_colors_background_and_scales_shape_lengths() {
        let image = json!({ "id": "00000003", "kind": "image", "x": 0, "y": 0, "w": 100, "h": 100,
            "rotation": 0, "src": null, "fit": "contain" });
        let elements = json!([text(0, 0, 10, 10, 10), shape(3), shape(0), image]);
        let out = serde_json::to_value(refit(design(1000, 1000, elements), 500, 500)).unwrap();
        let els = &out["elements"];
        let (t, s, img) = (&els[0], &els[1], &els[3]);
        assert_eq!(out["canvas"]["background"], "#123456");
        assert_eq!(t["rotation"], 30.5);
        assert_eq!(t["lineHeight"], 1.5);
        assert_eq!(t["color"], "#111111");
        assert_eq!(s["rotation"], 12.25);
        assert_eq!(s["fill"], "#E60012");
        assert_eq!(s["radius"], 5);
        assert_eq!(s["stroke"]["width"], 2);
        assert_eq!(els[2]["stroke"]["width"], 0);
        assert_eq!(img["w"], 50);
        assert_eq!(img["src"], Value::Null);
        assert_eq!(img["fit"], "contain");
    }

    fn path(x: i32, y: i32, w: u32, h: u32, d: &str) -> Value {
        json!({ "id": "00000004", "kind": "shape", "geom": "path", "d": d,
            "x": x, "y": y, "w": w, "h": h, "rotation": 0, "fill": null, "stroke": null })
    }

    #[test]
    fn clamps_to_limits_on_16_to_16384_and_passes_validate_design() {
        let preset: crate::Preset = serde_json::from_value(json!({
            "v": 1, "id": "0123456789abcdef", "name": "큰 판", "w": 16384, "h": 16384,
            "grid": { "cols": 1, "rows": 1 }, "outputs": ["png"], "dpi": 72,
            "colorSpace": "srgb", "fileNamePattern": "{project}_{preset}_{n}",
            "brand": { "logos": [], "colors": [],
                "titleFont": { "family": "Pretendard", "weight": 700 },
                "bodyFont": { "family": "Pretendard", "weight": 400 },
                "requiredTexts": [], "requiredTextPlacement": "bottomMargin" },
            "safeMargin": { "top": 0, "bottom": 0, "left": 0, "right": 0 },
            "logoAnchor": "none"
        }))
        .unwrap();
        // s=1024: 위치 -16384·100 → 범위 끝, 크기 32 → 32768(상한 그대로), 글자 20 → 상한
        let elements = json!([
            text(8, 8, 16, 16, 20),
            path(-16384, 100, 32, 1, "M0 0L32 1")
        ]);
        let out = refit(design(16, 16, elements), 16384, 16384);
        let l = limits();
        assert_eq!(
            text_box(&out),
            (8192, 8192, 16384, 16384, l.text_size_max_px)
        );
        let sh = &out.elements[1];
        assert_eq!((sh.x, sh.y), (l.element_pos_min_px, l.element_pos_max_px));
        assert_eq!((sh.w, sh.h), (l.element_size_max_px, 1024));
        assert_eq!(crate::validate_design(&out, &preset), vec![]);
    }

    #[test]
    fn path_numbers_scale_but_arc_angle_and_flags_stay() {
        // 지수·붙은 부호·`.5.5`·붙은 플래그(`1150` = 1,1,50)
        let d = "M10,20L-5.5e1.5h10-5A25 25 30 1150,0z";
        let want = "M20 40L-110 1h20 -10A50 50 30 1 1 100 0z";
        assert_eq!(scale_path(d, 2.0, 2.0).as_deref(), Some(want));
        // 소수 3자리 반올림·끝 0 제거·-0 → 0
        let rounded = scale_path("M0.0005 1.23456l1.5000 -0.0001", 1.0, 1.0);
        assert_eq!(rounded.as_deref(), Some("M0.001 1.235l1.5 0"));
    }

    #[test]
    fn path_parse_failure_or_too_long_keeps_original() {
        let long = format!("M{}", "1 ".repeat(2400));
        for bad in [
            "M10 20 X5",
            "10 20",
            "M1e999 0",
            "A1 1 0 2 0 1 1",
            "M1e 2",
            "Z5",
            long.as_str(),
        ] {
            assert_eq!(scale_path(bad, 1024.0, 1024.0), None, "{bad:.20}");
        }
        let els = json!([
            path(0, 0, 100, 100, "M10 20 X5"),
            path(0, 0, 100, 100, "M10 20")
        ]);
        let out = serde_json::to_value(refit(design(1000, 1000, els), 500, 500)).unwrap();
        assert_eq!(out["elements"][0]["d"], "M10 20 X5");
        assert_eq!(out["elements"][1]["d"], "M5 10");
    }
}
