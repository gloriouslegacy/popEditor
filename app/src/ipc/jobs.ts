import { Channel } from "@tauri-apps/api/core";
import type { Design, Preset } from "../domain";
import { call } from "./invoke";

/** 생성 요청(백엔드 `GenerateRequest`). `provider` = `"auto"` 또는 제공자 id, `authOverride` 는 "API 키로 재시도"(그 요청만). */
export type GenerateRequest = {
  presetId: string;
  prompt: string;
  /** tmp 자산 키(`assets.import` 결과의 key). */
  attachments: string[];
  templateId: string | null;
  count: number;
  provider: string;
  authOverride?: "apiKey";
};

/** 제공자 id·표시 이름. */
export type ProviderRef = { id: string; name: string };

/** 시안 경고(백엔드 `DesignWarning`). */
export type VariantWarning = { kind: "requiredMissing"; text: string } | { kind: "safeMargin"; id: string };

/** `done` 의 시안 한 칸. `imageAsText` = 제공자가 이미지 입력을 못 받아 첨부를 글로 전함. */
export type Variant = { design: Design; templateId: string; templateName: string; warnings: VariantWarning[]; imageAsText: boolean };

/** 이벤트 안 오류는 백엔드 형태 그대로(클래스 아님). 화면 문구는 `code`·`params` 로 만든다. */
export type JobError = { code: string; message: string; params: Record<string, string> };

/** 진행 이벤트(백엔드 `JobEvent`): started → [retrying] → done | failed | cancelled. 실행 전 실패는 failed 하나. */
export type JobEvent =
  | { type: "started"; jobId: string; provider: ProviderRef; stepped: boolean }
  | { type: "retrying"; reason: "badResponse" }
  | { type: "done"; requested: number; provider: ProviderRef; preset: Preset; designs: Variant[] }
  | { type: "failed"; error: JobError; retryOther: ProviderRef | null; retryKey: boolean }
  | { type: "cancelled" };

/** `unsubscribe` 뒤로는 그 작업의 이벤트가 `onEvent` 로 오지 않는다(작업은 계속 — 멈추려면 `cancel`). */
export type JobHandle = { jobId: string; unsubscribe: () => void };

/** 생성 시작(F5). 작업 ID 를 바로 받고 진행·결과는 Channel 로 `onEvent` 에 온다. 경계 검사 실패는 AppError 로 던진다. */
export async function generate(request: GenerateRequest, onEvent: (event: JobEvent) => void): Promise<JobHandle> {
  // 핸들러를 보내기 전에 단다 — 응답보다 먼저 오는 started 를 놓치지 않게.
  const channel = new Channel<JobEvent>(onEvent);
  const jobId = await call<string>("jobs_generate", { request, onEvent: channel });
  const unsubscribe = (): void => {
    channel.onmessage = () => {};
  };
  return { jobId, unsubscribe };
}

/** 취소 요청(F6). 결과는 그 작업 채널의 `cancelled`. 이미 끝난 ID 도 성공. */
export const cancel = (jobId: string): Promise<null> => call<null>("jobs_cancel", { jobId });
