// 캔버스 상호작용 좌표 계산(순수). 화면 px = 캔버스 px × scale.
import { limits, type Element } from "../../domain";

export type Rect = { x: number; y: number; w: number; h: number };
type Box = Pick<Element, "x" | "y" | "w" | "h" | "rotation">;

/** 상자 중심 기준으로 회전한 상자의 외접 사각형(캔버스 px). domain `isInSafeArea` 와 같은 식. */
export function boundsOf(el: Box): Rect {
  const rad = el.rotation * (Math.PI / 180);
  const sin = Math.abs(Math.sin(rad));
  const cos = Math.abs(Math.cos(rad));
  const w = el.w * cos + el.h * sin;
  const h = el.w * sin + el.h * cos;
  return { x: el.x + (el.w - w) / 2, y: el.y + (el.h - h) / 2, w, h };
}

/** 화면 표시용: 배율을 곱하고 0.01px 로 반올림(지수 표기 CSS 값을 피함). */
export function toScreen(r: Rect, scale: number): Rect {
  const px = (n: number) => Math.round(n * scale * 100) / 100;
  return { x: px(r.x), y: px(r.y), w: px(r.w), h: px(r.h) };
}

const pos = (n: number) => Math.min(Math.max(Math.round(n), limits.elementPosMinPx), limits.elementPosMaxPx);

/**
 * 드래그 위치: 시작 좌표 + 화면 이동량 ÷ 배율 → 정수 반올림, 범위 밖은 범위 끝(F8 가정).
 * 계산 결과가 유한하지 않으면(NaN·Infinity·배율 0) null — 부르는 쪽은 무시한다.
 */
export function dragTo(start: { x: number; y: number }, dx: number, dy: number, scale: number): { x: number; y: number } | null {
  const x = start.x + dx / scale;
  const y = start.y + dy / scale;
  if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
  return { x: pos(x), y: pos(y) };
}
