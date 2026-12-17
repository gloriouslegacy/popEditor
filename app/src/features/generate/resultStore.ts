import { useSyncExternalStore } from "react";
import { asAppError, assets, type JobEvent } from "../../ipc";

type Done = Extract<JobEvent, { type: "done" }>;

/**
 * 시안 비교 목록(F19) — 앱 전체에 하나, 메모리만(앱을 새로 켜면 빔). 화면 전환·탭 이동에도 남는다.
 * attachments = 그 생성 요청이 쓴 tmp 첨부 키(프로젝트를 만들 때 복사되므로 목록이 있는 동안 tmp 에 남긴다).
 * opened[i] = designs[i] 로 만든 프로젝트 id(아직 없으면 null).
 */
export type ResultList = Omit<Done, "type"> & { attachments: string[]; opened: (string | null)[] };

let list: ResultList | null = null;
const listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const getResultList = (): ResultList | null => list;

export function useResultList(): ResultList | null {
  return useSyncExternalStore(subscribe, getResultList);
}

/**
 * 생성 작업의 끝 이벤트로 목록을 바꾼다. 1안 이상 담긴 `done` 일 때만 바꾸고 true — 실패·취소·빈 결과면 앞 목록 유지(T19.4).
 * 바꾸면 tmp 에는 새 목록의 첨부 키 ∪ 지금 입력칸 첨부 키만 남긴다. 정리 실패는 목록에 영향이 없다(남은 tmp 는 앱 종료 때 비움).
 */
export function replace(ev: JobEvent, attachments: string[], inputKeys: string[]): boolean {
  if (ev.type !== "done" || ev.designs.length === 0) return false;
  const { requested, provider, preset, designs } = ev;
  list = { requested, provider, preset, designs, attachments, opened: designs.map(() => null) };
  listeners.forEach((l) => l());
  assets.retainTmp([...new Set([...attachments, ...inputKeys])]).catch((e: unknown) => asAppError(e, "assets_retain_tmp", "generate"));
  return true;
}
