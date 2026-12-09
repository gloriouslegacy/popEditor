import { useEffect, useId } from "react";
import { format, formatError } from "../../ui/messages";
import { clearError, recheck, useAiOverview } from "./aiStore";
import { ProviderRow } from "./ProviderRow";
import styles from "./Settings.module.css";

const COLS = ["L_AI_COL_ORDER", "L_AI_COL_PROVIDER", "L_AI_COL_INSTALL", "L_AI_COL_LOGIN", "L_AI_COL_PLAN", "L_AI_COL_IMAGE", "L_AI_COL_AUTH"];
/** 표 아래 안내, 한 줄에 한 문장. */
const HINTS = ["L_AI_HINT_PICK", "L_AI_HINT_AUTO", "L_AI_HINT_FAIL"];

/** AI 제공자 설정 모달(F2). 상태는 aiStore(백엔드 AiOverview)를 표시만 한다. 닫기 버튼·Esc 로 onClose. */
export function SettingsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { overview, busy, error } = useAiOverview();
  const titleId = useId();

  // 열릴 때마다 지난 오류를 지운다(닫았다 다시 열면 오류가 보이지 않음).
  useEffect(() => {
    if (open) clearError();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;
  const rows = overview ? overview.order.flatMap((id) => overview.rows.filter((r) => r.id === id)) : [];
  return (
    <div className={styles.bg}>
      <div className={styles.modal} role="dialog" aria-modal="true" aria-labelledby={titleId} data-testid="settings">
        <h2 id={titleId} className={styles.title}>
          {format("L_AI_TITLE")}
        </h2>
        <p className={styles.hint}>{format("L_AI_HINT_INTRO")}</p>
        {error && (
          <p className={styles.err} role="alert">
            {formatError(error)}
          </p>
        )}
        <table className={styles.table}>
          <thead>
            <tr>
              {COLS.map((c) => (
                <th key={c}>{format(c)}</th>
              ))}
            </tr>
          </thead>
          <tbody data-testid="provRows">
            {rows.map((r, i) => (
              <ProviderRow key={r.id} row={r} index={i} count={rows.length} busy={busy} />
            ))}
          </tbody>
        </table>
        {!overview && (
          <p className={styles.hint} role="status">
            {format("L_AI_LOGIN_CHECKING")}
          </p>
        )}
        <div className={styles.hint}>
          {HINTS.map((h) => (
            <div key={h}>{format(h)}</div>
          ))}
        </div>
        <div className={styles.foot}>
          <button type="button" data-testid="recheck" className={styles.btn} disabled={busy} onClick={() => void recheck()}>
            {format("L_AI_RECHECK")}
          </button>
          <button type="button" data-testid="close" className={`${styles.btn} ${styles.pri}`} onClick={onClose}>
            {format("L_CLOSE")}
          </button>
        </div>
      </div>
    </div>
  );
}
