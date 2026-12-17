import { useEffect, useState } from "react";
import { format } from "../../ui/messages";
import type { RunningState } from "./useGenerateJob";
import styles from "./Generate.module.css";

// 막대는 경과/60초, 95% 에서 멈춘다(단계 구분 없는 제공자 — F6 사용자 확정, s4-structure §3).
const BAR_FULL_SEC = 60;
const BAR_MAX_PCT = 95;

/** `started` 부터 센 경과 초. 백엔드 심장박동이 없어 화면이 1초마다 센다. */
function useElapsed(startedAt: number | null): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (startedAt === null) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [startedAt]);
  return startedAt === null ? 0 : Math.max(0, Math.floor((now - startedAt) / 1000));
}

/** 진행(F6 출력): 제공자·경과 초·막대·재요청 안내·취소 실패 원인. 취소 단추는 입력 카드의 멈춤 하나(T21.11). */
export function ProgressPanel({ state }: { state: RunningState }) {
  const sec = useElapsed(state.startedAt);
  return (
    <section className={styles.panel} data-testid="progress">
      <div className={styles.head}>
        <h2>{format("L_GEN_PROGRESS")}</h2>
        {state.provider && <span className={styles.hint}>{state.provider.name}</span>}
        <span className={styles.time}>{format("L_GEN_ELAPSED", { sec })}</span>
      </div>
      <div className={styles.bar} aria-hidden="true">
        <i style={{ width: `${Math.min(BAR_MAX_PCT, (sec / BAR_FULL_SEC) * 100)}%` }} />
      </div>
      {state.retrying && <p className={styles.hint}>{format("I_GEN_RETRYING")}</p>}
      {state.cancelError && (
        <p className={styles.err} role="alert">
          {state.cancelError}
        </p>
      )}
    </section>
  );
}
