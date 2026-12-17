import { limits, type Align, type Element, type FontRef } from "../../domain";
import type { MessageParams } from "../../ui/messages";

/** 속성 칸 한 개의 값(F8). 색 = 텍스트 color 또는 도형 fill(null = 채움 없음), aiNote undefined = 필드 삭제. */
export type FieldValue =
  | { field: "x" | "y" | "w" | "h" | "size"; value: number }
  | { field: "text"; value: string }
  | { field: "color"; value: string | null }
  | { field: "font"; value: FontRef }
  | { field: "align"; value: Align }
  | { field: "aiNote"; value: string | undefined };

/** 글자로 입력받는 칸(폰트·굵기·정렬은 고르는 값이라 검사 없음). */
export type InputField = Exclude<FieldValue["field"], "font" | "align">;

/** 칸 옆에 보일 오류. params.field 는 칸 이름 키(InputField) — 화면 라벨은 부르는 쪽이 바꾼다. */
export type FieldError = { code: "E_RANGE" | "E_FORMAT"; params: MessageParams };

/** 통과면 새 값, 거부면 오류 + 복원할 이전 값. */
export type FieldResult = { ok: true; value: FieldValue } | { ok: false; error: FieldError; value: FieldValue };

const INT_RANGES = {
  x: [limits.elementPosMinPx, limits.elementPosMaxPx],
  y: [limits.elementPosMinPx, limits.elementPosMaxPx],
  w: [limits.elementSizeMinPx, limits.elementSizeMaxPx],
  h: [limits.elementSizeMinPx, limits.elementSizeMaxPx],
  size: [limits.textSizeMinPx, limits.textSizeMaxPx],
} as const;

// shortcut: HEX 정규식이 presets presetDraft.ts 와 같은 줄의 복사본, 세 번째 쓰임(F9)에서 ui 로 올린다.
const HEX = /^#[0-9a-fA-F]{6}$/;

/** 글자 수 = 유니코드 코드 포인트(백엔드 chars().count() 와 같은 단위). */
const chars = (s: string) => [...s].length;

const range = (field: InputField, min: number, max: number): FieldError => ({ code: "E_RANGE", params: { field, min, max } });

/** 요소의 지금 값(거부 때 복원용). 칸이 그 종류에 없으면(예: 이미지의 text) 빈 값. */
function current(el: Element, field: InputField): FieldValue {
  switch (field) {
    case "text":
      return { field, value: el.kind === "text" ? el.text : "" };
    case "size":
      return { field, value: el.kind === "text" ? el.size : 0 };
    case "color":
      return { field, value: el.kind === "text" ? el.color : el.kind === "shape" ? el.fill : null };
    case "aiNote":
      return { field, value: el.kind === "image" ? el.aiNote : undefined };
    default:
      return { field, value: el[field] };
  }
}

function parse(el: Element, field: InputField, raw: string): FieldValue | FieldError {
  const s = raw.trim();
  switch (field) {
    case "text":
      return chars(raw) <= limits.textMaxChars ? { field, value: raw } : range(field, 0, limits.textMaxChars);
    case "aiNote":
      return chars(s) <= limits.imageNoteMaxChars ? { field, value: s || undefined } : range(field, 0, limits.imageNoteMaxChars);
    case "color":
      if (s === "" && el.kind === "shape") return { field, value: null };
      return HEX.test(s) ? { field, value: s } : { code: "E_FORMAT", params: { field, example: "#RRGGBB" } };
    default: {
      const [min, max] = INT_RANGES[field];
      const n = /^-?\d+$/.test(s) ? Number(s) : NaN;
      return n >= min && n <= max ? { field, value: n } : range(field, min, max);
    }
  }
}

/**
 * 속성 칸 즉시 검사(F8, 백엔드 validate_design 이 최종). 숫자 칸은 정수만(숫자 아님·소수 → E_RANGE),
 * 텍스트는 그대로·aiNote 는 앞뒤 공백을 지우고 비면 삭제, 색은 `#RRGGBB`(도형 빈 칸 = 채움 없음).
 */
export function checkField(el: Element, field: InputField, raw: string): FieldResult {
  const r = parse(el, field, raw);
  return "code" in r ? { ok: false, error: r, value: current(el, field) } : { ok: true, value: r };
}
