import { limits as L, type BoxPos, type BoxSize, type Design, type DesignChange, type FontRef, type Stroke } from "../../domain";
import { formatCount } from "../../ui/format";
import { format, type MessageParams } from "../../ui/messages";

/** 요약에 이름을 다 적는 변경 수(spec F7 메인 결정 M2). 나머지는 `외 <n>건`. */
const SHOWN = 5;

/** DesignChange 의 from·to 값 종류. */
type Value = number | string | null | BoxPos | BoxSize | FontRef | Stroke;

/** 기록 문구 상한(chatReplyMaxChars, 글자 = 코드 포인트). 넘으면 잘라 끝을 `…` 로(design-format F7-1). */
export function clip(s: string): string {
  const chars = [...s];
  return chars.length > L.chatReplyMaxChars ? `${chars.slice(0, L.chatReplyMaxChars - 1).join("")}…` : s;
}

function show(v: Value): string {
  if (v === null) return format("L_EDIT_SUM_NONE");
  if (typeof v !== "object") return String(v);
  if ("x" in v) return `${v.x},${v.y}`;
  if ("w" in v) return `${v.w}×${v.h}`;
  if ("family" in v) return `${v.family} ${v.weight}`;
  return `${v.color} ${v.width}px`;
}

/** 요소 이름: 역할이 있으면 역할, 없으면 시안(뒤 → 앞)에서 id 로 찾은 종류. */
function nameOf(c: DesignChange, designs: Design[]): string {
  if (c.role) return format(`L_ROLE_${c.role.toUpperCase()}`);
  const el = designs.flatMap((d) => d.elements).find((e) => e.id === c.id);
  return format(el ? `L_KIND_${el.kind.toUpperCase()}` : "L_KIND_ELEMENT");
}

function line(c: DesignChange, designs: Design[]): string {
  const name = nameOf(c, designs);
  const params: MessageParams = "from" in c ? { name, from: show(c.from), to: show(c.to) } : { name };
  return format(`L_EDIT_SUM_${c.kind.toUpperCase()}`, params);
}

/** 기록용 변경 요약(spec F7 출력): 변경 5개까지 + `외 <n>건`, 0개면 `변경 없음`. 길이는 `clip`. */
export function summarize(changes: DesignChange[], before: Design, after: Design): string {
  if (changes.length === 0) return format("L_EDIT_NO_CHANGE");
  const list = changes.slice(0, SHOWN).map((c) => line(c, [after, before])).join(", ");
  const rest = changes.length - SHOWN;
  return clip(rest > 0 ? format("L_EDIT_SUM_MORE", { list, n: formatCount(rest) }) : list);
}
