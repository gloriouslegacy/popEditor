// 캔버스 상호작용(s5 결정 1): DesignView 위 HTML 오버레이 — 선택·마우스 올림 테두리, 침범 표시, 설명 툴팁, 드래그.
import { useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import { DesignView, type Layouts } from "../../canvas";
import { safeAreaViolations, type Design, type Element, type SafeMargin } from "../../domain";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { boundsOf, dragTo, toScreen } from "./geometry";
import styles from "./Stage.module.css";

type Props = {
  design: Design;
  layouts: Layouts;
  urlOf: (key: string) => string;
  /** 시안 접근성 이름. */
  label: string;
  /** 프로젝트 프리셋 복사본의 안전 여백. */
  safeMargin: SafeMargin;
  selectedId: string | null;
  /** 화면 px ÷ 캔버스 px. 맞춤 계산은 부르는 쪽. */
  scale: number;
  onSelect: (id: string | null) => void;
  /** 드래그 중 새 위치(캔버스 px, 정수·범위 안). */
  onMove: (id: string, x: number, y: number) => void;
};

type Drag = { id: string; x: number; y: number; cx: number; cy: number };

const boxStyle = (el: Element, scale: number): CSSProperties => {
  const r = toScreen(boundsOf(el), scale);
  return { left: r.x, top: r.y, width: r.w, height: r.h };
};

const nameOf = (el: Element) => {
  if (el.kind === "image") return format("L_KIND_IMAGE");
  if (el.kind === "shape") return format("L_KIND_SHAPE");
  return el.text.split("\n")[0] || format("L_FIELD_TEXT");
};

const idAt = (target: EventTarget) => (target as HTMLElement).closest<HTMLElement>("[data-el]")?.dataset.el ?? null;

export function Stage({ design, layouts, urlOf, label, safeMargin, selectedId, scale, onSelect, onMove }: Props) {
  const drag = useRef<Drag | null>(null);
  const [hoverId, setHoverId] = useState<string | null>(null);
  const violations = useMemo(() => new Set(safeAreaViolations(design, { safeMargin })), [design, safeMargin]);
  const find = (id: string | null) => design.elements.find((e) => e.id === id);
  const selected = find(selectedId);
  const hovered = find(hoverId);

  const down = (ev: PointerEvent<HTMLDivElement>) => {
    if (ev.button !== 0) return;
    const id = idAt(ev.target);
    onSelect(id);
    setHoverId(null);
    const el = find(id);
    if (!el) return;
    drag.current = { id: el.id, x: el.x, y: el.y, cx: ev.clientX, cy: ev.clientY };
    ev.currentTarget.setPointerCapture(ev.pointerId);
  };
  const move = (ev: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return setHoverId(idAt(ev.target));
    const to = dragTo(d, ev.clientX - d.cx, ev.clientY - d.cy, scale);
    if (to) onMove(d.id, to.x, to.y);
  };
  const end = () => {
    drag.current = null;
  };
  const key = (id: string) => (ev: KeyboardEvent) => {
    if (ev.key !== "Enter" && ev.key !== " ") return;
    ev.preventDefault();
    onSelect(id);
  };

  const { w, h } = design.canvas;
  return (
    <div
      className={styles.stage}
      style={{ width: w * scale, height: h * scale }}
      data-testid="stage"
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={end}
      onPointerCancel={end}
      onPointerLeave={() => setHoverId(null)}
    >
      <DesignView design={design} layouts={layouts} urlOf={urlOf} label={label} />
      {design.elements.map((el) => (
        <button
          key={el.id}
          type="button"
          className={styles.hit}
          style={boxStyle(el, scale)}
          data-el={el.id}
          aria-label={nameOf(el)}
          aria-pressed={el.id === selectedId}
          onKeyDown={key(el.id)}
        />
      ))}
      {design.elements
        .filter((el) => violations.has(el.id))
        .map((el) => (
          <div key={el.id} className={styles.warn} style={boxStyle(el, scale)} data-testid="safe-out">
            <span className={styles.warnLabel}>
              <Icon name="warning" />
              {format("L_SAFE_OUT")}
            </span>
          </div>
        ))}
      {hovered && hovered !== selected && <div className={styles.hover} style={boxStyle(hovered, scale)} />}
      {selected && <div className={styles.selected} style={boxStyle(selected, scale)} data-testid="selection" />}
      {hovered?.kind === "image" && hovered.aiNote && (
        <div role="tooltip" className={styles.tip} style={tipStyle(hovered, scale)}>
          {hovered.aiNote}
        </div>
      )}
    </div>
  );
}

/** 설명 툴팁 자리: 요소 외접 상자 바로 아래(간격은 CSS). */
const tipStyle = (el: Element, scale: number): CSSProperties => {
  const r = toScreen(boundsOf(el), scale);
  return { left: r.x, top: r.y + r.h };
};
