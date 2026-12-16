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

export function subscribe(listener: () => void): () => void {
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

/** 로그인 끝 이벤트가 실어 온 개요(백엔드가 재확인한 값)로 바꾼다. */
export const replaceOverview = (overview: settings.AiOverview): void => set({ overview });

/** 백엔드가 이미 재확인한 상태를 다시 읽는다(CLI 재확인 없음). busy 중이면 그 요청의 응답이 대신한다. */
export const reload = (): Promise<boolean> => run(settings.get);

const MODELS_FRESH_MS = 60_000;
/** 연결별 모델 목록 새로 고침이 끝난 시각. 진행 중은 Infinity(늘 새것으로 보여 다시 부르지 않음). */
const modelsRefreshed = new Map<string, number>();

/** 목록을 읽을 수 있는 연결: HTTP 연결 + agy(`agy models`). claude·codex 는 백엔드가 E_FORMAT 이라 부르지 않는다(메인 결정 2026-12-16). */
const listable = (c: settings.ConnRow): boolean => c.transport === "http" || c.id === "agy";

/**
 * 모델 목록 새로 고침(F2 2026-12-16 — 설정 AI 절·연결 칩 팝업을 열 때): 목록을 읽을 수 있고 직접 고를 수 있는(direct) 연결만,
 * 진행 중이거나 60초 안에 끝난 연결은 건너뛴다. 실패는 알림 없이 백엔드 표시(modelsFailed)로만 — 다 끝나면 개요를 다시 읽는다.
 */
export async function refreshModels(): Promise<void> {
  const now = Date.now();
  const ids = (state.overview?.conns ?? [])
    .filter((c) => c.direct && listable(c) && now - (modelsRefreshed.get(c.id) ?? -Infinity) >= MODELS_FRESH_MS)
    .map((c) => c.id);
  if (ids.length === 0) return;
  ids.forEach((id) => modelsRefreshed.set(id, Infinity));
  const one = async (id: string) => {
    try {
      await settings.refreshModels(id);
    } catch (e) {
      // 백엔드 오류는 백엔드가 남기고 modelsFailed 로 보인다 — 여기서는 E_IPC(버그)만 남긴다.
      asAppError(e);
    } finally {
      modelsRefreshed.set(id, Date.now());
    }
  };
  await Promise.all(ids.map(one));
  await reload();
}

/** 우선순위를 한 칸 위(-1)·아래(1)로. 끝이면 아무것도 안 한다. */
export async function move(id: settings.SubId, dir: -1 | 1): Promise<void> {
  const ov = state.overview;
  if (!ov) return;
  const i = ov.order.findIndex((o) => o === id);
  const j = i + dir;
  if (i < 0 || j < 0 || j >= ov.order.length) return;
  const order = [...ov.order];
  [order[i], order[j]] = [order[j], order[i]];
  await run(() => settings.setOrder(order), { ...ov, order });
}

/** '이 앱에서 쓰지 않음'(false)·'다시 쓰기'(true). 요청이 성공했을 때만 true. */
export async function setEnabled(id: settings.SubId, enabled: boolean): Promise<boolean> {
  const ov = state.overview;
  if (!ov) return false;
  const disabled = ov.disabled.filter((d) => d !== id).concat(enabled ? [] : [id]);
  return run(() => settings.setEnabled(id, enabled), { ...ov, disabled });
}

/** CLI 로그아웃·OpenRouter 연결 해제. 결과 상태는 백엔드가 재확인해 돌려주므로 낙관 갱신 없음. 성공했을 때만 true. */
export async function logout(id: settings.LoginConn): Promise<boolean> {
  return run(() => settings.logout(id));
}

/** 모델(null = CLI 기본값)·강도를 함께 보낸다. 값 검사는 백엔드(E_FORMAT). 요청이 성공했을 때만 true. */
export async function setModel(id: string, model: string | null, effort: settings.Effort | null): Promise<boolean> {
  const ov = state.overview;
  if (!ov) return false;
  const conns = ov.conns.map((c) => (c.id === id ? { ...c, choice: { ...c.choice, model, effort } } : c));
  return run(() => settings.setModel(id, model, effort), { ...ov, conns });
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
