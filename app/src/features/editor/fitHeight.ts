import { limits } from "../../domain";

/**
 * 텍스트 넘침 높이 확장(F8, s5 결정 5). 레이아웃 결과 contentHeight 가 상자 h 보다 크면
 * ceil(contentHeight)(상한 elementSizeMaxPx), 아니면 h 그대로 — 줄이지 않는다.
 */
export function fitHeight(h: number, contentHeight: number): number {
  return contentHeight > h ? Math.min(Math.ceil(contentHeight), limits.elementSizeMaxPx) : h;
}
