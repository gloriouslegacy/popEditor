import type { AppError, settings } from "../../ipc";
import { format } from "../../ui/messages";
import { clearError, getAiState } from "./aiStore";

/** locked: 키링이 잠겨 모든 연결의 키 조작이 막힘(overview.keyLocked). listFailed: 모델 목록 조회 실패(overview.modelsFailed). */
export type CardProps = { conn: settings.ConnRow; busy: boolean; locked: boolean; listFailed: boolean };

export const actName = (name: string, key: string) => format("L_SUB_ACTION", { name, action: format(key) });

/** aiStore 가 남긴 실패를 꺼낸다 — 절 위가 아니라 그 카드에 한 번만 보이도록 지운다. */
export function takeError(): AppError | null {
  const e = getAiState().error;
  if (e) clearError();
  return e;
}
