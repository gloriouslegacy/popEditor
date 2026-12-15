import { Channel } from "@tauri-apps/api/core";
import type { Design, DesignChange, DesignWarning, Preset } from "../domain";
import { call } from "./invoke";
import type { Effort } from "./settings";

/** 이번 요청만의 모델·추론 강도(F5). `provider` = 화면에 보인 실행 대상 — 실제 실행 대상과 다르면 백엔드가 버리고 설정값을 쓴다.
 * 강도를 지원하는 제공자는 effort 필수(null 이면 E_FORMAT). */
export type GenerateChoice = { provider: string; model: string | null; effort: Effort | null };

/** 생성 요청(백엔드 `GenerateRequest`). `provider` = `"auto"` 또는 제공자 id. `choice` 가 없으면 실행 대상의 설정값. */
export type GenerateRequest = {
  presetId: string;
  prompt: string;
  /** tmp 자산 키(`assets.import` 결과의 key). */
  attachments: string[];
  templateId: string | null;
  count: number;
  provider: string;
  choice?: GenerateChoice | null;
  /** 칩으로 고른 스킬 이름(고른 순, F15). 없으면 백엔드가 빈 배열로 받는다. */
  skills?: string[];
};

/** 제공자 id·표시 이름. */
export type ProviderRef = { id: string; name: string };

/** 시안 경고 = 생성물 `DesignWarning`. */
export type VariantWarning = DesignWarning;

/** `done` 의 시안 한 칸. `imageAsText` = 제공자가 이미지 입력을 못 받아 첨부를 글로 전함. */
export type Variant = { design: Design; templateId: string; templateName: string; warnings: VariantWarning[]; imageAsText: boolean };

/** 이벤트 안 오류는 백엔드 형태 그대로(클래스 아님). 화면 문구는 `code`·`params` 로 만든다. */
export type JobError = { code: string; message: string; params: Record<string, string> };

/** 진행 이벤트(백엔드 `JobEvent`): started → [retrying] → done | failed | cancelled. 실행 전 실패는 failed 하나. */
export type JobEvent =
  | { type: "started"; jobId: string; provider: ProviderRef; stepped: boolean }
  | { type: "retrying"; reason: "badResponse" }
  | { type: "done"; requested: number; provider: ProviderRef; preset: Preset; designs: Variant[] }
  | { type: "failed"; error: JobError; retryOther: ProviderRef | null }
  | { type: "cancelled" };

/** `unsubscribe` 뒤로는 그 작업의 이벤트가 `onEvent` 로 오지 않는다(작업은 계속 — 멈추려면 `cancel`). */
export type JobHandle = { jobId: string; unsubscribe: () => void };

/** AI 대화 수정 요청(백엔드 `EditJobRequest`, F7). 시안·프리셋은 화면이 넘기고 결과 저장(`projects.recordEdit`)도 화면 몫.
 * `projectId` 는 로그 상관용, `provider` 는 화면이 고른 제공자 id(자동 없음). */
export type EditRequest = {
  projectId: string;
  preset: Preset;
  design: Design;
  message: string;
  /** 선택 요소 id(시안에 있어야 한다). */
  selected?: string | null;
  provider: string;
  /** 이번 요청만의 모델·강도. `choice.provider` 는 `provider` 와 같아야 한다(다르면 E_FORMAT). 없으면 그 제공자의 설정값. */
  choice?: GenerateChoice | null;
  /** 칩으로 고른 스킬 이름(고른 순, F15). 없으면 백엔드가 빈 배열로 받는다. */
  skills?: string[];
};

/** 수정 진행 이벤트(백엔드 `JobEvent` 중 수정 흐름): started → [retrying] → edited | failed | cancelled.
 * `skipped` > 0 이면 일부 변경을 적용하지 못함. */
export type EditEvent =
  | Exclude<JobEvent, { type: "done" }>
  | { type: "edited"; provider: ProviderRef; design: Design; changes: DesignChange[]; skipped: number };

// 핸들러를 보내기 전에 단다 — 응답보다 먼저 오는 started 를 놓치지 않게.
async function start<E>(cmd: string, request: unknown, onEvent: (event: E) => void): Promise<JobHandle> {
  const channel = new Channel<E>(onEvent);
  const jobId = await call<string>(cmd, { request, onEvent: channel });
  const unsubscribe = (): void => {
    channel.onmessage = () => {};
  };
  return { jobId, unsubscribe };
}

/** 생성 시작(F5). 작업 ID 를 바로 받고 진행·결과는 Channel 로 `onEvent` 에 온다. 경계 검사 실패는 AppError 로 던진다. */
export const generate = (request: GenerateRequest, onEvent: (event: JobEvent) => void): Promise<JobHandle> =>
  start("jobs_generate", request, onEvent);

/** AI 대화 수정 시작(F7). 구독·해제·오류는 `generate` 와 같다. 취소는 `cancel` 공용. */
export const edit = (request: EditRequest, onEvent: (event: EditEvent) => void): Promise<JobHandle> => start("jobs_edit", request, onEvent);

/** 취소 요청(F6). 결과는 그 작업 채널의 `cancelled`. 이미 끝난 ID 도 성공. */
export const cancel = (jobId: string): Promise<null> => call<null>("jobs_cancel", { jobId });
