import { limits, type Design, type Element } from "../../domain";
import type { FieldValue } from "./fieldRules";

/** 편집 중 시안(s5 결정 2). rev 는 시안이 바뀔 때마다 1 증가(선택만으로는 그대로). */
export type EditorState = { design: Design; selected: string | null; rev: number };

export type EditorAction =
  | { type: "select"; id: string | null }
  /** 드래그 끝 좌표(캔버스 px) — 정수 반올림, 범위 밖은 범위 끝으로(F8 가정). */
  | { type: "move"; id: string; x: number; y: number }
  /** 검사를 통과한 속성 값(fieldRules). 그 종류에 없는 칸이면 그대로. */
  | { type: "setProp"; id: string; value: FieldValue };

export const initEditor = (design: Design): EditorState => ({ design, selected: null, rev: 0 });

const pos = (n: number) => Math.min(Math.max(Math.round(n), limits.elementPosMinPx), limits.elementPosMaxPx);

/** path 의 w·h 를 바꿔도 geom d 는 그대로(F8, 2026-12-09 사용자 확정) — 상자 필드만 바꾼다. */
function setField(el: Element, { field, value }: FieldValue): Element {
  switch (field) {
    case "x":
    case "y":
    case "w":
    case "h":
      return { ...el, [field]: value };
    case "text":
    case "size":
    case "font":
    case "align":
      return el.kind === "text" ? { ...el, [field]: value } : el;
    case "color":
      if (el.kind === "shape") return { ...el, fill: value };
      return el.kind === "text" && value !== null ? { ...el, color: value } : el;
    case "aiNote": {
      if (el.kind !== "image") return el;
      const next = { ...el };
      delete next.aiNote;
      return value === undefined ? next : { ...next, aiNote: value };
    }
  }
}

/** id 요소를 바꾼다. 없는 id·값이 같으면 같은 state(rev 그대로). */
function update(state: EditorState, id: string, change: (el: Element) => Element): EditorState {
  const els = state.design.elements;
  const i = els.findIndex((e) => e.id === id);
  if (i < 0) return state;
  const next = change(els[i]);
  if (JSON.stringify(next) === JSON.stringify(els[i])) return state;
  const elements = els.map((e, j) => (j === i ? next : e));
  return { ...state, design: { ...state.design, elements }, rev: state.rev + 1 };
}

export function editorReducer(state: EditorState, action: EditorAction): EditorState {
  switch (action.type) {
    case "select":
      return state.selected === action.id ? state : { ...state, selected: action.id };
    case "move":
      return update(state, action.id, (el) => ({ ...el, x: pos(action.x), y: pos(action.y) }));
    case "setProp":
      return update(state, action.id, (el) => setField(el, action.value));
  }
}
