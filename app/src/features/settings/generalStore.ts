import { useSyncExternalStore } from "react";
import { settings } from "../../ipc";
import { getAiState, subscribe as subscribeAi } from "./aiStore";

// 시작 값은 aiStore.load 의 settings_get 응답에 실려 온다(settings_get 을 두 번 부르지 않는다).
let saved: settings.General | null = null;
const listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  const offAi = subscribeAi(listener);
  return () => {
    listeners.delete(listener);
    offAi();
  };
}

/** 일반 항목(F12 D6). 저장에 성공한 값이 우선, 없으면 백엔드 overview 의 값, 아직 못 받았으면 null. */
export const getGeneral = (): settings.General | null => saved ?? getAiState().overview?.general ?? null;

export function useGeneral(): settings.General | null {
  return useSyncExternalStore(subscribe, getGeneral);
}

/** 백엔드가 돌려준 저장 값으로 바꾼다. 실패하면 값은 그대로이고 오류는 부른 쪽으로 올린다. */
export async function setGeneral(general: settings.General): Promise<void> {
  saved = await settings.setGeneral(general);
  listeners.forEach((l) => l());
}
