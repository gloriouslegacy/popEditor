import { createElement, type ReactNode } from "react";
import type { Design, Element } from "../domain";
import { imageAttrs, shapeNode, textLines, transformOf, type TextLayout } from "./svg";

/** 텍스트 요소 id → 레이아웃(`fonts_layout` 결과). 아직 없는 요소의 글자는 그리지 않는다. */
export type Layouts = Readonly<Partial<Record<string, TextLayout>>>;

type Props = {
  design: Design;
  layouts: Layouts;
  /** 자산 키 → 이미지 주소(popasset 주소 조립은 호출하는 쪽). */
  urlOf: (key: string) => string;
  /** 접근성 이름. */
  label: string;
};

/** 시안 한 장을 SVG 로 그린다(render.md R1). 크기는 감싸는 상자를 따르고 비율은 캔버스 그대로. */
export function DesignView({ design, layouts, urlOf, label }: Props) {
  const { w, h, background } = design.canvas;
  return (
    <svg viewBox={`0 0 ${w} ${h}`} width="100%" height="100%" role="img" aria-label={label}>
      <rect width={w} height={h} fill={background} />
      {design.elements.map((el) => (
        <g key={el.id} transform={transformOf(el)}>
          {body(el, layouts, urlOf)}
        </g>
      ))}
    </svg>
  );
}

function body(el: Element, layouts: Layouts, urlOf: (key: string) => string): ReactNode {
  switch (el.kind) {
    case "image":
      // shortcut: 빈 자리(src null)는 그리지 않음, 템플릿 썸네일에 자리 표시가 필요해지면 다시 본다.
      return el.src === null ? null : <image {...imageAttrs(el, urlOf(el.src))} />;
    case "shape": {
      const { tag, attrs } = shapeNode(el);
      return createElement(tag, attrs);
    }
    case "text": {
      const layout = layouts[el.id];
      if (!layout) return null;
      return textLines(el, el.text, layout).map((line, i) => (
        <text key={i} x={line.x} y={line.y} fontSize={el.size} fill={el.color} xmlSpace="preserve">
          {line.runs.map((run, j) => (
            <tspan key={j} fontFamily={run.fontFamily} fontWeight={run.fontWeight}>
              {run.text}
            </tspan>
          ))}
        </text>
      ));
    }
  }
}
