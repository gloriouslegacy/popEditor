import { limits as L } from "../../domain";
import { format, formatError } from "../../ui/messages";

/** 시안 수 기본값(명세 F5 "기본 3"). */
export const DEFAULT_COUNT = 3;

/** 시안 수 버튼 값(designsMin~designsMax). */
export const COUNTS = Array.from({ length: L.designsMax - L.designsMin + 1 }, (_, i) => L.designsMin + i);

/** 입력 중 요청. presetId null = 고를 프리셋 없음. */
export type GenerateDraft = { presetId: string | null; prompt: string; count: number; attachments: string[] };

/** 만들기 버튼이 넘기는 요청(프롬프트는 앞뒤 공백을 뺀 값, attachments 는 tmp 자산 키). */
export type GenerateInput = { presetId: string; prompt: string; count: number; attachments: string[] };

/** 프롬프트 즉시 검사 — 백엔드 jobs accept 와 같은 규칙(앞뒤 공백 뺀 글자 수 1~promptMaxChars). */
export function promptError(prompt: string): string | null {
  const n = [...prompt.trim()].length;
  const field = format("L_FIELD_PROMPT");
  if (n === 0) return formatError({ code: "E_REQUIRED", params: { field } });
  return n > L.promptMaxChars ? formatError({ code: "E_RANGE", params: { field, min: 1, max: L.promptMaxChars } }) : null;
}

/** 시안 수 검사(designsMin~designsMax 정수). */
export function countError(count: number): string | null {
  const ok = Number.isInteger(count) && count >= L.designsMin && count <= L.designsMax;
  return ok ? null : formatError({ code: "E_RANGE", params: { field: format("L_FIELD_COUNT"), min: L.designsMin, max: L.designsMax } });
}

/** 만들기 버튼 활성 규칙: 프리셋을 골랐고 프롬프트·시안 수가 범위 안. */
export const canSubmit = (d: GenerateDraft): boolean => d.presetId !== null && !promptError(d.prompt) && !countError(d.count);

/** 보낼 요청. canSubmit 이 true 일 때만 부른다. */
export const toInput = (d: GenerateDraft & { presetId: string }): GenerateInput => ({
  presetId: d.presetId,
  prompt: d.prompt.trim(),
  count: d.count,
  attachments: d.attachments,
});
