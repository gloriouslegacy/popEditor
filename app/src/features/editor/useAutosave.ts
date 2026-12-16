import { useEffect, useState, useSyncExternalStore } from "react";
import type { Design } from "../../domain";
import { AppError, log, projects, toAppError } from "../../ipc";
import { format } from "../../ui/messages";

/** 마지막 변경 뒤 기다림(ms). */
export const DEBOUNCE_MS = 300;
/** 계속 바뀌어도 첫 변경 뒤 이 안에 저장을 시작한다(F10 "변경 후 1초 안에"). */
export const MAX_WAIT_MS = 1000;
/** 실패 뒤 최신 값으로 다시 시도하는 간격(F10 예시). */
export const RETRY_MS = 30_000;

/** 상태줄이 보는 자동 저장 상태. savedAt 은 그릴 때 화면 언어로 표기한다(언어를 바꾸면 바로 따름). */
export type SaveState =
  | { status: "idle" }
  | { status: "saving" }
  | { status: "saved"; savedAt: Date }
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

// 가장 최근에 만든 saver 의 세대. 상태 저장소에는 이 세대의 saver 만 쓴다(이전 프로젝트의 늦은 응답 무시).
let generation = 0;

/**
 * 프로젝트 하나의 자동 저장기. 변경은 300ms 묶고 maxWait 1초, 저장 중 변경은 끝난 뒤 최신 값으로 한 번 더,
 * 실패하면 최신 값으로 30초마다 재시도. dispose 는 타이머를 지우고 남은 변경(실패분 포함)을 한 번만 보낸다(재시도 없음).
 */
class Saver {
  private readonly gen = ++generation;
  private readonly id: string;
  private pending: Design | undefined;
  private saving = false;
  private disposed = false;
  /** 진행 중인 run 수. 0 보다 크면 새 저장을 시작하지 않는다. */
  private held = 0;
  /** 마지막 저장의 실패. 성공하면 지운다(saveNow 가 결과로 돌려준다). */
  private failure: AppError | undefined;
  /** 마지막 저장의 결과 처리까지 끝나면 풀리는 약속(거부되지 않음). */
  private inflight: Promise<void> | undefined;
  private debounce: ReturnType<typeof setTimeout> | undefined;
  private maxWait: ReturnType<typeof setTimeout> | undefined;
  private retry: ReturnType<typeof setTimeout> | undefined;

  constructor(id: string) {
    this.id = id;
  }

  private show(next: SaveState): void {
    if (this.gen === generation) set(next);
  }

  private readonly flush = (): void => {
    [this.debounce, this.maxWait, this.retry].forEach(clearTimeout);
    this.debounce = this.maxWait = this.retry = undefined;
    if (this.saving || this.held > 0 || this.pending === undefined) return;
    const design = this.pending;
    this.pending = undefined;
    this.saving = true;
    this.show({ status: "saving" });
    this.inflight = saveOnce(this.id, design).then(
      () => {
        this.saving = false;
        this.failure = undefined;
        this.show({ status: "saved", savedAt: new Date() });
        if (this.pending !== undefined) this.flush();
      },
      (e: unknown) => {
        this.saving = false;
        this.pending ??= design;
        this.failure = asAppError(e);
        this.show({ status: "error", error: this.failure });
        if (this.disposed) log.error("editor autosave E_SAVE unsaved=true");
        else this.retry = setTimeout(this.flush, RETRY_MS);
      },
    );
  };

  change(design: Design): void {
    if (this.disposed) return;
    this.pending = design;
    if (this.saving) return;
    clearTimeout(this.retry);
    clearTimeout(this.debounce);
    this.debounce = setTimeout(this.flush, DEBOUNCE_MS);
    this.maxWait ??= setTimeout(this.flush, MAX_WAIT_MS);
  }

  dispose(): void {
    this.disposed = true;
    this.flush();
  }

  /**
   * 대기 변경(실패분 포함)을 지금 저장하고, 이어지는 저장까지 끝나기를 기다린다. 대기분·진행 중 저장이 없으면 저장 없이 끝난다.
   * 실패하면 그 오류로 거부하고 재시도는 평소대로. run 중(held)이면 run 이 끝나며 저장하므로 기다리지 않는다 — 부르는 쪽이 run 과 줄 세운다(useProject).
   */
  async saveNow(): Promise<void> {
    for (;;) {
      if (!this.saving) this.flush();
      if (!this.saving) return;
      await this.inflight;
      if (this.failure) throw this.failure;
    }
  }

  /**
   * 진행 중 저장(성공·실패)이 끝난 뒤 대기 변경·재시도를 버리고 action 실행.
   * 성공하면 action 중 변경도 버리고 saved — 부르는 쪽이 백엔드가 쓴 시안으로 화면을 바꾼다(F7 결과 적용·되돌리기, F10 재적용).
   * 실패하면 action 중 변경은 끝난 뒤 바로 저장.
   */
  async run<T>(action: () => T | Promise<T>): Promise<T> {
    this.held++;
    try {
      await this.inflight;
      this.pending = undefined;
      this.flush();
      const result = await action();
      this.pending = undefined;
      this.show({ status: "saved", savedAt: new Date() });
      return result;
    } finally {
      this.held--;
      this.flush();
    }
  }
}

/**
 * useAutosave 반환: 바뀐 시안을 넘기는 함수 + `run(action)`(F7 결과 적용·되돌리기를 자동 저장과 엇갈리지 않게, 성공하면 action 중 변경은 버림)
 * + `saveNow()`(F9 출력으로 가기 전 대기 변경을 저장하고 기다림, 대기분 없으면 저장 안 함).
 */
export type Autosave = ((design: Design) => void) & { run<T>(action: () => T | Promise<T>): Promise<T>; saveNow(): Promise<void> };

/**
 * 열린 프로젝트의 자동 저장(F10). 돌려준 함수에 바뀐 시안을 넘긴다 — 편집 내용은 부르는 쪽 state 에 그대로 남는다.
 * 백엔드가 이미 저장한 값(열기·재적용 결과)은 넘기지 않는다. 언마운트·프로젝트가 바뀌면 타이머를 정리한다.
 */
export function useAutosave(projectId: string): Autosave {
  const [handle] = useState(createHandle);
  useEffect(() => {
    const s = new Saver(projectId);
    handle.attach(s);
    set({ status: "idle" });
    return () => s.dispose();
  }, [projectId, handle]);
  return handle.autosave;
}

/** 화면 수명 동안 바뀌지 않는 Autosave 와, effect 가 지금 saver 를 끼우는 attach. */
function createHandle() {
  let saver: Saver | null = null;
  const autosave: Autosave = Object.assign((design: Design) => saver?.change(design), {
    // saver 는 첫 effect 에서 생긴다 — run 은 이벤트 처리에서만 부른다.
    run: <T>(action: () => T | Promise<T>) => saver!.run(action),
    saveNow: () => saver!.saveNow(),
  });
  return { autosave, attach: (s: Saver) => void (saver = s) };
}
