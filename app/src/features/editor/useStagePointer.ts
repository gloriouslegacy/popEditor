import { useRef, useState, type PointerEvent } from "react";
import type { Design } from "../../domain";
import { dragTo } from "./geometry";

/** lastX·lastY: 마지막으로 알린 위치(시작 = 요소 위치) — 같은 위치는 다시 알리지 않음. */
type Drag = { id: string; x: number; y: number; cx: number; cy: number; lastX: number; lastY: number };

// DesignView 의 SVG 도 data-el 을 가지므로 오버레이 버튼만 본다.
const idAt = (target: EventTarget) =>
  (target as HTMLElement).closest<HTMLElement>("button[data-el]")?.dataset.el ?? null;

/** 캔버스 포인터: 누르면 선택·끌기 시작, 끄는 동안 새 위치 알림, 끌지 않을 때는 마우스 올림 요소. handlers 는 Stage 바깥 div 에 펼친다. */
export function useStagePointer(
  elements: Design["elements"],
  scale: number,
  onSelect: (id: string | null) => void,
  onMove: (id: string, x: number, y: number) => void,
) {
  const drag = useRef<Drag | null>(null);
  const [hoverId, setHoverId] = useState<string | null>(null);
  const down = (ev: PointerEvent<HTMLDivElement>) => {
    if (ev.button !== 0) return;
    const id = idAt(ev.target);
    onSelect(id);
    setHoverId(null);
    const el = elements.find((e) => e.id === id);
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
  const handlers = {
    onPointerDown: down,
    onPointerMove: move,
    onPointerUp: end,
    onPointerCancel: end,
    onPointerLeave: () => setHoverId(null),
  };
  return { hoverId, handlers };
}
