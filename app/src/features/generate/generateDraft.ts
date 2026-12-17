import { limits as L } from "../../domain";
import type { jobs, settings } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { providerError as checkProvider, requestChoice, type ConnValue } from "../settings";

/** 시안 수 기본값(명세 F5 "기본 3"). */
export const DEFAULT_COUNT = 3;

/** 시안 수 버튼 값(designsMin~designsMax). */
export const COUNTS = Array.from({ length: L.designsMax - L.designsMin + 1 }, (_, i) => L.designsMin + i);

/** 입력 중 요청. presetId null = 고를 프리셋 없음. provider null = 고른 연결 없음(기본 AI 없음, F22). */
export type GenerateDraft = { presetId: string | null; prompt: string; count: number; attachments: string[]; provider: string | null };

/** 만들기 버튼이 넘기는 요청(프롬프트는 앞뒤 공백을 뺀 값, attachments 는 tmp 자산 키, provider = 고른 연결 id, choice 없음 = 그 연결 설정값, skills 없음 = 칩 없음). */
export type GenerateInput = {
  presetId: string;
  prompt: string;
  count: number;
  attachments: string[];
  provider: string;
  choice?: jobs.GenerateChoice;
  skills?: string[];
};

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

/** 제공자 칸 검사(F5 예외) — provider null = 고른 연결 없음(E_NO_PROVIDER, F22 자동 없음). 규칙은 settings 의 providerError. */
export const providerError = (ov: settings.AiOverview | null, provider: string | null): string | null => checkProvider(ov, provider);

/** 칩 값 → 요청 provider(null = 고른 연결 없음)와 choice(고른 연결의 설정값에 이번 요청 모델·강도를 덮음). */
export function connRequest(ov: settings.AiOverview | null, v: ConnValue | null): Pick<GenerateDraft, "provider"> & Pick<GenerateInput, "choice"> {
  const provider = v?.pick ?? null;
  const base = ov && provider ? requestChoice(ov, provider) : null;
  return { provider, ...(base && { choice: { ...base, model: v?.model ?? base.model, effort: v?.effort ?? base.effort } }) };
}

/** 만들기 버튼 활성 규칙: 프리셋을 골랐고 프롬프트·시안 수가 범위 안. */
export const canSubmit = (d: GenerateDraft): boolean => d.presetId !== null && !promptError(d.prompt) && !countError(d.count);

/** 보낼 요청. canSubmit 이 true 이고 연결을 골랐을 때만 부른다. */
export const toInput = (d: GenerateDraft & { presetId: string; provider: string }): GenerateInput => ({
  presetId: d.presetId,
  prompt: d.prompt.trim(),
  count: d.count,
  attachments: d.attachments,
  provider: d.provider,
});
