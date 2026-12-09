// canvas/svg: 요소 → SVG 속성 순수 함수(render.md R1). 그리기 규칙은 여기만, DesignView 는 JSX 로 옮기기만 한다.
import type { SVGAttributes } from "react";
import type { Element, Fit, FontRef, ImageProps, ShapeProps } from "../domain";

/** 백엔드 `fonts_layout` 응답 요소(render::layout `TextLayout`, serde camelCase). 범위는 content 의 UTF-8 바이트 위치. */
export type ByteRange = { start: number; end: number };
export type LayoutGlyph = { id: number; cluster: number; xAdvance: number; xOffset: number; yOffset: number };
export type LayoutRun = { font: FontRef; textRange: ByteRange; width: number; glyphs: LayoutGlyph[] };
/** 요소 좌표계(px). x 는 정렬 반영, baselineY 는 기준선. */
export type LayoutLine = { textRange: ByteRange; x: number; baselineY: number; width: number; runs: LayoutRun[] };
export type TextLayout = { lines: LayoutLine[]; contentHeight: number; fallback: boolean };

type Box = Pick<Element, "x" | "y" | "w" | "h" | "rotation">;

/** 회전은 상자 중심 기준 시계 방향(design-format F2). 0 이면 변환 없음. */
export function transformOf(el: Box): string | undefined {
  return el.rotation === 0 ? undefined : `rotate(${el.rotation} ${el.x + el.w / 2} ${el.y + el.h / 2})`;
}

const FIT: Record<Fit, string> = { cover: "xMidYMid slice", contain: "xMidYMid meet", fill: "none" };

export function imageAttrs(el: Box & ImageProps, href: string): SVGAttributes<SVGImageElement> {
  return { href, x: el.x, y: el.y, width: el.w, height: el.h, preserveAspectRatio: FIT[el.fit] };
}

export type ShapeNode = { tag: "rect" | "ellipse" | "line" | "path"; attrs: SVGAttributes<SVGElement> };

/** line = 상자 세로 중앙의 가로선, path 의 d 는 상자 기준 좌표(design-format F2). */
export function shapeNode(el: Box & ShapeProps): ShapeNode {
  const paint = { fill: el.fill ?? "none", stroke: el.stroke?.color ?? "none", strokeWidth: el.stroke?.width };
  switch (el.geom) {
    case "rect":
      return { tag: "rect", attrs: { ...paint, x: el.x, y: el.y, width: el.w, height: el.h, rx: el.radius } };
    case "ellipse":
      return { tag: "ellipse", attrs: { ...paint, cx: el.x + el.w / 2, cy: el.y + el.h / 2, rx: el.w / 2, ry: el.h / 2 } };
    case "line": {
      const y = el.y + el.h / 2;
      return { tag: "line", attrs: { ...paint, x1: el.x, y1: y, x2: el.x + el.w, y2: y } };
    }
    case "path":
      return { tag: "path", attrs: { ...paint, d: el.d, transform: `translate(${el.x} ${el.y})` } };
  }
}

export type TextRun = { fontFamily: string; fontWeight: number; text: string };
export type TextLine = { x: number; y: number; runs: TextRun[] };

const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** 레이아웃 줄을 캔버스 좌표의 줄로. 브라우저 줄바꿈을 쓰지 않도록 줄마다 따로 놓는다(R1). */
export function textLines(el: Box, content: string, layout: TextLayout): TextLine[] {
  const bytes = encoder.encode(content);
  return layout.lines.map((line) => ({
    x: el.x + line.x,
    y: el.y + line.baselineY,
    runs: line.runs.map(({ font, textRange }) => ({
      // 따옴표로 감싸 공백·숫자로 시작하는 패밀리 이름도 한 이름으로 읽힌다.
      fontFamily: JSON.stringify(font.family),
      fontWeight: font.weight,
      text: decoder.decode(bytes.subarray(textRange.start, textRange.end)),
    })),
  }));
}
