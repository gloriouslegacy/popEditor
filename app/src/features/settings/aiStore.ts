import { useSyncExternalStore } from "react";
import { AppError, log, settings, toAppError } from "../../ipc";
import { validateKey } from "./keyInput";

/** 배지·설정 창이 함께 보는 AI 제공자 상태(F2). overview null = 아직 못 받음. 키 원문은 어디에도 두지 않는다. */
export type AiState = { overview: settings.AiOverview | null; busy: boolean; error: AppError | null };

let state: AiState = { overview: null, busy: false, error: null };
let loadStarted = false;
const listeners = new Set<() => void>();

function set(patch: Partial<AiState>): void {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const getAiState = (): AiState => state;

/** 모듈 단위 저장소 구독 — 어느 컴포넌트에서 불러도 같은 값. */
export function useAiOverview(): AiState {
  return useSyncExternalStore(subscribe, getAiState);
}

// 백엔드 오류는 백엔드가 이미 남겼으니 표시만. AppError 가 아닌 값(버그)은 E_IPC 로 보이고 앱 로그에 한 줄(D6-1, presets 화면과 같은 규칙).
function asAppError(e: unknown): AppError {
  const err = toAppError(e, "settings");
  if (err !== e) log.error("settings E_IPC");
  return err;
}

/**
 * 요청 하나. busy 중이면 무시(연속 클릭 가드). optimistic 을 먼저 보이고, 응답 overview 로 항상 교체(백엔드가 최종).
 * 실패하면 요청 전 overview 로 원복하고 error 에 남긴다. 요청이 실제로 성공했을 때만 true.
 */
async function run(req: () => Promise<settings.AiOverview>, optimistic?: settings.AiOverview): Promise<boolean> {
  if (state.busy) return false;
  const before = state.overview;
  set({ busy: true, error: null, overview: optimistic ?? before });
  try {
    set({ overview: await req(), busy: false });
    return true;
  } catch (e) {
    set({ overview: before, busy: false, error: asAppError(e) });
    return false;
  }
}

/** 설정 창을 다시 열 때 지난 오류를 지운다. */
export const clearError = (): void => set({ error: null });

/** 앱 시작 때 1회(StrictMode 이중 호출도 1회). 다시 읽기는 recheck. */
export async function load(): Promise<void> {
  if (loadStarted) return;
  loadStarted = true;
  await run(settings.get);
}

export async function recheck(): Promise<void> {
  await run(settings.recheck);
}

/** 우선순위를 한 칸 위(-1)·아래(1)로. 끝이면 아무것도 안 한다. */
export async function move(id: string, dir: -1 | 1): Promise<void> {
  const ov = state.overview;
  if (!ov) return;
  const i = ov.order.indexOf(id);
  const j = i + dir;
  if (i < 0 || j < 0 || j >= ov.order.length) return;
  const order = [...ov.order];
  [order[i], order[j]] = [order[j], order[i]];
  await run(() => settings.setOrder(order), { ...ov, order });
}

/** 키가 없는 행의 API 키 방식은 호출 없이 거부(백엔드와 같은 E_FORMAT field=auth). */
export async function setAuth(id: string, mode: settings.AuthMode): Promise<void> {
  const ov = state.overview;
  const row = ov?.rows.find((r) => r.id === id);
  if (!ov || !row) return;
  if (mode === "apiKey" && row.keyLast4 === null) {
    set({ error: new AppError("E_FORMAT", "settings_set_auth E_FORMAT", { field: "auth", example: "account" }) });
    return;
  }
  const rows = ov.rows.map((r) => (r.id === id ? { ...r, auth: mode } : r));
  await run(() => settings.setAuth(id, mode), { ...ov, rows });
}

/** 모델(null = CLI 기본값)·강도를 함께 보낸다. 값 검사는 백엔드(E_FORMAT). 요청이 성공했을 때만 true. */
export async function setModel(id: string, model: string | null, effort: settings.Effort | null): Promise<boolean> {
  const ov = state.overview;
  if (!ov) return false;
  const rows = ov.rows.map((r) => (r.id === id ? { ...r, choice: { ...r.choice, model, effort } } : r));
  return run(() => settings.setModel(id, model, effort), { ...ov, rows });
}

/**
 * 형식이 틀리면 ipc 를 부르지 않는다. 키는 이 호출 안에서만 쓰고 상태·error 에 남기지 않는다.
 * 저장 요청이 성공했을 때만 true(busy 로 무시·검증 실패·ipc 실패는 false).
 */
export async function saveKey(id: string, key: string): Promise<boolean> {
  const bad = validateKey(key);
  if (bad) {
    set({ error: new AppError(bad.code, `settings_save_key ${bad.code}`, bad.params) });
    return false;
  }
  return run(() => settings.saveKey(id, key));
}

export async function removeKey(id: string): Promise<void> {
  await run(() => settings.removeKey(id));
}

/** OS 잠금 해제 창을 띄운다. 거절하면 오류 없이 잠긴 overview 가 온다. */
export async function unlockKeys(): Promise<void> {
  await run(settings.unlockKeys);
}
