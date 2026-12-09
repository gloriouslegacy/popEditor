// 캔버스 상호작용(s5 결정 1): DesignView 위 HTML 오버레이 — 선택·마우스 올림 테두리, 침범 표시, 설명 툴팁, 드래그.
import { useId, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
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

/** lastX·lastY: 마지막으로 알린 위치(시작 = 요소 위치) — 같은 위치는 다시 알리지 않음. */
type Drag = { id: string; x: number; y: number; cx: number; cy: number; lastX: number; lastY: number };

const boxStyle = (el: Element, scale: number): CSSProperties => {
  const r = toScreen(boundsOf(el), scale);
  return { left: r.x, top: r.y, width: r.w, height: r.h };
};

const nameOf = (el: Element) => {
  if (el.kind === "image") return format("L_KIND_IMAGE");
  if (el.kind === "shape") return format("L_KIND_SHAPE");
  return el.text.split("\n")[0] || format("L_FIELD_TEXT");
};

// DesignView 의 SVG 도 data-el 을 가지므로 오버레이 버튼만 본다.
const idAt = (target: EventTarget) =>
  (target as HTMLElement).closest<HTMLElement>("button[data-el]")?.dataset.el ?? null;

/** 설명 툴팁을 띄울 요소(설명 있는 이미지)만 그대로, 아니면 undefined. */
const noted = (el?: Element) => (el?.kind === "image" && el.aiNote ? el : undefined);

export function Stage({ design, layouts, urlOf, label, safeMargin, selectedId, scale, onSelect, onMove }: Props) {
  const drag = useRef<Drag | null>(null);
  const [hoverId, setHoverId] = useState<string | null>(null);
  const [focusId, setFocusId] = useState<string | null>(null);
  const tipId = useId();
  const violations = useMemo(() => new Set(safeAreaViolations(design, { safeMargin })), [design, safeMargin]);
  const find = (id: string | null) => design.elements.find((e) => e.id === id);
  const selected = find(selectedId);
  const hovered = find(hoverId);
  const tip = noted(hovered) ?? noted(find(focusId));

  const down = (ev: PointerEvent<HTMLDivElement>) => {
    if (ev.button !== 0) return;
    const id = idAt(ev.target);
    onSelect(id);
    setHoverId(null);
    const el = find(id);
    if (!el) return;
    drag.current = { id: el.id, x: el.x, y: el.y, cx: ev.clientX, cy: ev.clientY, lastX: el.x, lastY: el.y };
    ev.currentTarget.setPointerCapture(ev.pointerId);
  };
  const move = (ev: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return setHoverId(idAt(ev.target));
    const to = dragTo(d, ev.clientX - d.cx, ev.clientY - d.cy, scale);
    if (!to || (to.x === d.lastX && to.y === d.lastY)) return;
    d.lastX = to.x;
    d.lastY = to.y;
    onMove(d.id, to.x, to.y);
  };
  const end = () => {
    drag.current = null;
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
      {/* 배경은 누르기 버튼 없음: 빈 곳 클릭 = 선택 해제, 배경 선택은 레이어 목록. */}
      {design.elements
        .filter((el) => el.role !== "background")
        .map((el) => (
          <Hit
            key={el.id}
            el={el}
            scale={scale}
            pressed={el.id === selectedId}
            tipId={el === tip ? tipId : undefined}
            onSelect={onSelect}
            onFocus={setFocusId}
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
      {tip?.kind === "image" && (
        <div id={tipId} role="tooltip" className={styles.tip} style={tipStyle(tip, scale)}>
          {tip.aiNote}
        </div>
      )}
    </div>
  );
}

type HitProps = {
  el: Element;
  scale: number;
  pressed: boolean;
  /** 보이는 설명 툴팁 id(이 요소의 것일 때만). */
  tipId?: string;
  onSelect: (id: string) => void;
  onFocus: (id: string | null) => void;
};

/** 요소 외접 상자 크기의 투명 버튼: 누르기·끌기·키보드 포커스 자리. */
function Hit({ el, scale, pressed, tipId, onSelect, onFocus }: HitProps) {
  const key = (ev: KeyboardEvent) => {
    if (ev.key !== "Enter" && ev.key !== " ") return;
    ev.preventDefault();
    onSelect(el.id);
  };
  return (
    <button
      type="button"
      className={styles.hit}
      style={boxStyle(el, scale)}
      data-el={el.id}
      aria-label={nameOf(el)}
      aria-pressed={pressed}
      aria-describedby={tipId}
      onKeyDown={key}
      onFocus={() => onFocus(el.id)}
      onBlur={() => onFocus(null)}
    />
  );
}

/** 설명 툴팁 자리: 요소 외접 상자 바로 아래(간격은 CSS). */
const tipStyle = (el: Element, scale: number): CSSProperties => {
  const r = toScreen(boundsOf(el), scale);
  return { left: r.x, top: r.y + r.h };
};
