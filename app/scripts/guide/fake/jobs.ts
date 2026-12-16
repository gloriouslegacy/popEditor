// 생성·수정 작업 가짜: 백엔드 `JobEvent` 순서(started → done | failed, 수정은 started → edited)를 Channel 로 보낸다.
// 결과는 고정값(fixtures)이라 다시 찍어도 같다. `fail` 이면 생성이 로그인 필요(E_LOGIN)로 끝난다 — ⑨ 자주 겪는 문제 장.
import type { Design, DesignChange, Preset } from "../../../src/domain";
import type { GenerateRequest, Imported, jobs, JobEvent, ProviderRef } from "../../../src/ipc";
import fixtureAssets from "../fixtures/assets.json";
import type { GuideData } from "./backend";
import type { Channel } from "./tauri";

type Handler = (args: unknown) => unknown;

/** 백엔드 `short_name` 과 같은 표시 이름(문구 L_CONN_CLAUDE). */
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const PRICE_DOWN = 170;
let seq = 0;

/** 작업 ID 를 바로 돌려주고 이벤트는 다음 틱부터 차례로 — 실제처럼 invoke 응답과 진행이 따로 온다. */
function start<E>(onEvent: Channel<E>, events: (jobId: string) => E[]): string {
  const jobId = `guide-job-${++seq}`;
  events(jobId).forEach((ev, i) => setTimeout(() => onEvent.onmessage(ev), 100 * (i + 1)));
  return jobId;
}

/** 예시 5 "제목을 더 크게, 가격을 아래에" 의 고정 결과: 제목 글자·상자 1.2배, 가격 아래로. 데이터의 "예시를 끝낸 뒤" 시안도 이것으로 만든다. */
export function cafeEdit(before: Design): { design: Design; changes: DesignChange[] } {
  const changes: DesignChange[] = [];
  const elements = before.elements.map((el) => {
    if (el.kind === "text" && el.role === "title") {
      const [size, h] = [Math.round(el.size * 1.2), Math.round(el.h * 1.2)];
      changes.push({ id: el.id, role: el.role, kind: "size", from: el.size, to: size });
      changes.push({ id: el.id, role: el.role, kind: "resize", from: { w: el.w, h: el.h }, to: { w: el.w, h } });
      return { ...el, size, h };
    }
    if (el.role === "price") {
      const y = el.y + PRICE_DOWN;
      changes.push({ id: el.id, role: el.role, kind: "move", from: { x: el.x, y: el.y }, to: { x: el.x, y } });
      return { ...el, y };
    }
    return el;
  });
  return { design: { ...before, elements }, changes };
}

/** 작업·첨부 명령 처리 함수. 첨부는 어떤 파일이든 예시 사진 한 장으로 받는다(가짜 invoke 는 파일 이름 헤더를 받지 않음). */
export function jobHandlers(data: GuideData, presetOf: (id: string) => Preset | undefined, fail: boolean): Record<string, Handler> {
  const generated = (jobId: string, request: GenerateRequest): JobEvent[] => {
    const preset = presetOf(request.presetId);
    if (!preset) throw new Error(`fake jobs: unknown preset ${request.presetId}`);
    const started: JobEvent = { type: "started", jobId, provider: CLAUDE, stepped: false };
    if (fail) {
      const error = { code: "E_LOGIN", message: "jobs_generate E_LOGIN", params: { provider: "L_CONN_CLAUDE" } };
      return [started, { type: "failed", error, retryOther: null }];
    }
    return [started, { type: "done", requested: request.count, provider: CLAUDE, preset, designs: data.variants.slice(0, request.count) }];
  };
  const { photo } = fixtureAssets;
  return {
    assets_import: (): Imported => ({ key: photo.key, name: photo.file, mime: photo.mime, w: photo.w, h: photo.h }),
    jobs_generate: (args) => {
      const { request, onEvent } = args as { request: GenerateRequest; onEvent: Channel<JobEvent> };
      return start(onEvent, (jobId) => generated(jobId, request));
    },
    jobs_edit: (args) => {
      const { request, onEvent } = args as { request: jobs.EditRequest; onEvent: Channel<jobs.EditEvent> };
      const { design, changes } = cafeEdit(request.design);
      return start<jobs.EditEvent>(onEvent, (jobId) => [
        { type: "started", jobId, provider: CLAUDE, stepped: false },
        { type: "edited", provider: CLAUDE, design, changes, skipped: 0 },
      ]);
    },
    jobs_cancel: () => null,
  };
}
