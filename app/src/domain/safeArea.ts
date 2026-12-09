// 안전 여백 침범 판정 — Rust core `warnings.rs` 의 `violates_safe_area` 와 같은 규칙(spec F5·F8).
// 공유 fixture `app/shared/fixtures/safe-area/` 로 같은 결과를 검사한다.
import type { Canvas } from "./gen/Canvas";
import type { Design } from "./gen/Design";
import type { Element } from "./gen/Element";
import type { Preset } from "./gen/Preset";
import type { SafeMargin } from "./gen/SafeMargin";

/** 부동소수 오차 허용(px). Rust `EPS_PX` 와 같은 값. */
const EPS_PX = 1e-6;

type Box = Pick<Element, "role" | "x" | "y" | "w" | "h" | "rotation">;

/**
 * 상자 중심 기준으로 회전한 상자의 외접 사각형이 안전 여백 안쪽 사각형 안이면 true(경계에 닿으면 안쪽).
 * role `background` 는 판정하지 않고 true.
 */
export function isInSafeArea(el: Box, canvas: Pick<Canvas, "w" | "h">, m: SafeMargin): boolean {
  if (el.role === "background") return true;
  const cx = el.x + el.w / 2;
  const cy = el.y + el.h / 2;
  // Rust f64::to_radians 와 같은 식(deg * (PI / 180)).
  const rad = el.rotation * (Math.PI / 180);
  const sin = Math.sin(rad);
  const cos = Math.cos(rad);
  const halfX = (Math.abs(el.w * cos) + Math.abs(el.h * sin)) / 2;
  const halfY = (Math.abs(el.w * sin) + Math.abs(el.h * cos)) / 2;
  return !(
    cx - halfX < m.left - EPS_PX ||
    cy - halfY < m.top - EPS_PX ||
    cx + halfX > canvas.w - m.right + EPS_PX ||
    cy + halfY > canvas.h - m.bottom + EPS_PX
  );
}

/** 안전 여백을 침범한 요소 id 목록(겹침 순서). Rust `design_warnings` 의 safeMargin 부분과 같다. */
export function safeAreaViolations(design: Design, preset: Pick<Preset, "safeMargin">): string[] {
  return design.elements
    .filter((el) => !isInSafeArea(el, design.canvas, preset.safeMargin))
    .map((el) => el.id);
}
