import { useCallback, useEffect, useRef, useSyncExternalStore } from "react";
import type { Design } from "../../domain";
import { AppError, log, projects, toAppError } from "../../ipc";
import { format } from "../../ui/messages";

/** 마지막 변경 뒤 기다림(ms). */
export const DEBOUNCE_MS = 300;
/** 계속 바뀌어도 첫 변경 뒤 이 안에 저장을 시작한다(F10 "변경 후 1초 안에"). */
export const MAX_WAIT_MS = 1000;
/** 실패 뒤 최신 값으로 다시 시도하는 간격(F10 예시). */
export const RETRY_MS = 30_000;

/** 상태줄이 보는 자동 저장 상태. savedAt 은 표시용 `HH:MM`. */
export type SaveState =
  | { status: "idle" }
  | { status: "saving" }
  | { status: "saved"; savedAt: string }
  | { status: "error"; error: AppError };

// editor 화면과 shell 상태줄(SaveStatus)이 함께 보는 모듈 단위 저장소.
let state: SaveState = { status: "idle" };
const listeners = new Set<() => void>();

function set(next: SaveState): void {
  state = next;
  listeners.forEach((l) => l());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** 자동 저장 상태 구독 — 어느 컴포넌트에서 불러도 같은 값. */
export function useSaveState(): SaveState {
  return useSyncExternalStore(subscribe, () => state);
}

const hhmm = (d: Date) => `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

// 백엔드 오류는 백엔드가 이미 남겼다(D6-1). AppError 가 아닌 값(버그)만 E_IPC 로 보이고 한 줄.
function asAppError(e: unknown): AppError {
  const err = toAppError(e, "editor");
  if (err !== e) log.error("editor autosave E_IPC");
  return err;
}

/** 저장 한 번. 없는 id(null)는 백엔드가 성공으로 남기므로 여기서 WARN 한 줄 뒤 E_FILE_BROKEN 실패로 본다. */
async function saveOnce(id: string, design: Design): Promise<void> {
  if (await projects.saveDesign(id, design)) return;
  log.warn("editor projects_save_design E_FILE_BROKEN missing=true");
  throw new AppError("E_FILE_BROKEN", "projects_save_design E_FILE_BROKEN", { file: format("L_EDITOR_THIS_PROJECT") });
}

/**
 * 프로젝트 하나의 자동 저장기. 변경은 300ms 묶고 maxWait 1초, 저장 중 변경은 끝난 뒤 최신 값으로 한 번 더,
 * 실패하면 최신 값으로 30초마다 재시도. dispose 는 타이머를 지우고 남은 변경(실패분 포함)을 한 번만 보낸다(재시도 없음).
 */
function createSaver(id: string) {
  let pending: Design | undefined;
  let saving = false;
  let disposed = false;
  let debounce: ReturnType<typeof setTimeout> | undefined;
  let maxWait: ReturnType<typeof setTimeout> | undefined;
  let retry: ReturnType<typeof setTimeout> | undefined;
  const clearAll = () => [debounce, maxWait, retry].forEach(clearTimeout);

  const flush = () => {
    clearAll();
    debounce = maxWait = retry = undefined;
    if (saving || pending === undefined) return;
    const design = pending;
    pending = undefined;
    saving = true;
    set({ status: "saving" });
    saveOnce(id, design).then(
      () => {
        saving = false;
        set({ status: "saved", savedAt: hhmm(new Date()) });
        if (pending !== undefined) flush();
      },
      (e: unknown) => {
        saving = false;
        pending ??= design;
        set({ status: "error", error: asAppError(e) });
        if (disposed) log.error("editor autosave E_SAVE unsaved=true");
        else retry = setTimeout(flush, RETRY_MS);
      },
    );
  };

  return {
    change(design: Design) {
      if (disposed) return;
      pending = design;
      if (saving) return;
      clearTimeout(retry);
      clearTimeout(debounce);
      debounce = setTimeout(flush, DEBOUNCE_MS);
      maxWait ??= setTimeout(flush, MAX_WAIT_MS);
    },
    dispose() {
      disposed = true;
      flush();
    },
  };
}

/**
 * 열린 프로젝트의 자동 저장(F10). 돌려준 함수에 바뀐 시안을 넘긴다 — 편집 내용은 부르는 쪽 state 에 그대로 남는다.
 * 백엔드가 이미 저장한 값(열기·재적용 결과)은 넘기지 않는다. 언마운트·프로젝트가 바뀌면 타이머를 정리한다.
 */
export function useAutosave(projectId: string): (design: Design) => void {
  const saver = useRef<ReturnType<typeof createSaver> | null>(null);
  useEffect(() => {
    const s = createSaver(projectId);
    saver.current = s;
    set({ status: "idle" });
    return () => s.dispose();
  }, [projectId]);
  return useCallback((design: Design) => saver.current?.change(design), []);
}
