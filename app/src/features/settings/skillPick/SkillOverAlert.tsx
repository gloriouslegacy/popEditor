import type { AppError } from "../../../ipc";
import { format, formatError } from "../../../ui/messages";
import styles from "./Pick.module.css";

/** 스킬 합계 초과·쓸 수 없는 칩 안내 + 설정 열기(스킬 절) — 보내기를 막는 동안 입력칸 아래(F15). 오류가 없으면 그리지 않는다. */
export function SkillOverAlert({ error, onOpen }: { error: AppError | null; onOpen: () => void }) {
  if (!error) return null;
  return (
    <div className={styles.over} role="alert">
      <p>{formatError(error)}</p>
      <button type="button" onClick={onOpen}>
        {format("L_SKILL_OPEN_SETTINGS")}
      </button>
    </div>
  );
}
