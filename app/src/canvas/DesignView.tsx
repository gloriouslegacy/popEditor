import { createElement, type ReactNode } from "react";
import type { Design, Element, TextLayout } from "../domain";
import { imageAttrs, shapeNode, textLines, transformOf } from "./svg";

/** 텍스트 요소 id → 레이아웃(`fonts_layout` 결과). 아직 없는 요소의 글자는 그리지 않는다. */
export type Layouts = Readonly<Partial<Record<string, TextLayout>>>;

type Props = {
  design: Design;
  layouts: Layouts;
  /** 자산 키 → 이미지 주소(popasset 주소 조립은 호출하는 쪽). */
  urlOf: (key: string) => string;
  /** 접근성 이름. */
  label: string;
  /** 빈 이미지 자리(src null)를 회색 상자로 그린다(템플릿 썸네일). 기본은 그리지 않음. */
  placeholders?: boolean;
};

/** 자리 표시 상자 채움. 어느 캔버스 배경 위에서도 보이게 중간 회색 반투명. */
const PLACEHOLDER = { fill: "#8E8E95", fillOpacity: 0.6 };

/** 시안 한 장을 SVG 로 그린다(render.md R1). 크기는 감싸는 상자를 따르고 비율은 캔버스 그대로. */
export function DesignView({ design, layouts, urlOf, label, placeholders = false }: Props) {
  const { w, h, background } = design.canvas;
  return (
    <svg viewBox={`0 0 ${w} ${h}`} width="100%" height="100%" role="img" aria-label={label}>
      <rect width={w} height={h} fill={background} />
      {design.elements.map((el) => (
        <g key={el.id} data-el={el.id} transform={transformOf(el)}>
          {body(el, layouts, urlOf, placeholders)}
        </g>
      ))}
    </svg>
  );
}

function body(el: Element, layouts: Layouts, urlOf: (key: string) => string, placeholders: boolean): ReactNode {
  switch (el.kind) {
    case "image":
      if (el.src !== null) return <image {...imageAttrs(el, urlOf(el.src))} />;
      return placeholders ? <rect x={el.x} y={el.y} width={el.w} height={el.h} {...PLACEHOLDER} /> : null;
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
