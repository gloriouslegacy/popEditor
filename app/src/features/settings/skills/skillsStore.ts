import { useSyncExternalStore } from "react";
import { asAppError, skills, type AppError } from "../../../ipc";
import { checkSkill } from "./skillRules";

/** 설정 창 스킬 절과 입력칸 팝업이 함께 보는 스킬 목록(F15). rows null = 아직 못 받음. */
export type SkillsState = { rows: skills.SkillRow[] | null; busy: boolean; error: AppError | null };

let state: SkillsState = { rows: null, busy: false, error: null };
let loadStarted = false;
const listeners = new Set<() => void>();

function set(patch: Partial<SkillsState>): void {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const getSkillsState = (): SkillsState => state;

export function useSkills(): SkillsState {
  return useSyncExternalStore(subscribe, getSkillsState);
}

/** 설정 창을 다시 열 때 지난 오류를 지운다. */
export const clearError = (): void => set({ error: null });

/** 목록을 다시 읽는다. 실패하면 지난 목록을 두고 error 에 남긴다. 성공했을 때만 true. */
export async function refresh(): Promise<boolean> {
  try {
    set({ rows: await skills.list() });
    return true;
  } catch (e) {
    set({ error: asAppError(e, "skills_list", "skills") });
    return false;
  }
}

/** 처음 한 번만(StrictMode 이중 호출도 한 번). 다시 읽기는 refresh. */
export async function load(): Promise<void> {
  if (loadStarted) return;
  loadStarted = true;
  await refresh();
}

/** 바꾸는 요청 하나. busy 중이면 부르지 않고 null(연속 클릭 가드). 끝나면 busy 를 푼다. */
async function exclusive<T>(req: () => Promise<T>): Promise<T | null> {
  if (state.busy) return null;
  set({ busy: true, error: null });
  try {
    return await req();
  } finally {
    set({ busy: false });
  }
}

const builtinNames = (): string[] => (state.rows ?? []).filter((r) => r.builtin).map((r) => r.name);

/**
 * 폼 저장. 사전 검사(skillRules)에 걸리면 백엔드를 부르지 않는다. 실패는 AppError 로 던져 폼이 칸 옆에 보인다.
 * `exists` 면 아무것도 쓰지 않았으므로 목록을 그대로 두고 결과만 돌려준다(확인 뒤 overwrite 로 다시). busy 중이면 null.
 */
export async function save(input: skills.SkillInput): Promise<skills.SaveOutcome | null> {
  const bad = checkSkill(input, builtinNames());
  if (bad) throw bad;
  return exclusive(async () => {
    let outcome: skills.SaveOutcome;
    try {
      outcome = await skills.save(input);
    } catch (e) {
      throw asAppError(e, "skills_save", "skills");
    }
    if (outcome.status === "saved") await refresh();
    return outcome;
  });
}

/** 내 스킬 삭제(확인은 부르는 쪽). 실패하면 error 에 남긴다. 성공했을 때만 true. */
export async function remove(name: string): Promise<boolean> {
  const done = await exclusive(async () => {
    try {
      await skills.remove(name);
    } catch (e) {
      set({ error: asAppError(e, "skills_delete", "skills") });
      return false;
    }
    await refresh();
    return true;
  });
  return done === true;
}

/** 켜기 스위치. 먼저 바꿔 보이고, 실패하면 요청 전 목록으로 되돌린다. 없어진 스킬(null)이면 목록을 다시 읽는다. 성공했을 때만 true. */
export async function setEnabled(name: string, enabled: boolean): Promise<boolean> {
  const before = state.rows;
  const patch = (rows: skills.SkillRow[] | null, row: Partial<skills.SkillRow>) =>
    rows?.map((r) => (r.name === name ? { ...r, ...row } : r)) ?? null;
  const done = await exclusive(async () => {
    set({ rows: patch(before, { enabled }) });
    try {
      const row = await skills.setEnabled(name, enabled);
      if (row) set({ rows: patch(state.rows, row) });
      else await refresh();
      return true;
    } catch (e) {
      set({ rows: before, error: asAppError(e, "skills_set_enabled", "skills") });
      return false;
    }
  });
  return done === true;
}
