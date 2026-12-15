import { useEffect, useId, useRef } from "react";
import { format, formatError } from "../../ui/messages";
import { clearError, recheck, useAiOverview } from "./aiStore";
import { ProviderRow } from "./ProviderRow";
import styles from "./Settings.module.css";
import { UsageSettings } from "./usage/UsageSettings";

const COLS = ["ORDER", "PROVIDER", "INSTALL", "LOGIN", "PLAN", "IMAGE", "KEY"].map((c) => `L_AI_COL_${c}`);
/** 표 위 소개와 표 아래 안내, 한 줄에 한 문장. */
const INTRO = ["L_AI_HINT_RUN", "L_AI_HINT_LIMIT"];
const HINTS = ["L_AI_KEY_STORE_HINT", "L_AI_HINT_PICK", "L_AI_HINT_AUTO", "L_AI_HINT_FAIL"];

const Lines = ({ keys }: { keys: string[] }) => (
  <div>
    {keys.map((k) => (
      <p key={k}>{format(k)}</p>
    ))}
  </div>
);

/** AI 제공자 설정 모달(F2). 상태는 aiStore(백엔드 AiOverview)를 표시만 한다. 닫기 버튼·Esc 로 onClose. */
export function SettingsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { overview, busy, error } = useAiOverview();
  const titleId = useId();
  const modal = useRef<HTMLDivElement>(null);

  // 열리면 포커스를 창으로 옮기고, 닫히면 연 버튼으로 돌려준다.
  useEffect(() => {
    if (!open) return;
    const opener = document.activeElement as HTMLElement | null;
    modal.current?.focus();
    return () => opener?.focus();
  }, [open]);

  // 열릴 때마다 지난 오류를 지운다(닫았다 다시 열면 오류가 보이지 않음).
  useEffect(() => {
    if (open) clearError();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      if (e.key !== "Tab" || !modal.current) return;
      // 끝에서 반대쪽 끝으로 돈다. 포커스가 창 자체나 창 밖(-1)이어도 창 안 첫·끝 요소로 보낸다.
      const items = [...modal.current.querySelectorAll<HTMLElement>("button:enabled, select:enabled, input:enabled")];
      const at = items.indexOf(document.activeElement as HTMLElement);
      const edge = e.shiftKey ? 0 : items.length - 1;
      if (at !== -1 && at !== edge) return;
      e.preventDefault();
      items[e.shiftKey ? items.length - 1 : 0]?.focus();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;
  const rows = overview ? overview.order.flatMap((id) => overview.rows.filter((r) => r.id === id)) : [];
  // 암호 저장소는 하나라 한 행이라도 잠겼으면 모든 행의 키 저장·삭제가 막힌다(백엔드 규칙과 같음).
  const locked = rows.some((r) => r.keyLocked);
  return (
    <div className={styles.bg}>
      <div ref={modal} tabIndex={-1} className={styles.modal} role="dialog" aria-modal="true" aria-labelledby={titleId} data-testid="settings">
        <h2 id={titleId}>{format("L_AI_TITLE")}</h2>
        <Lines keys={INTRO} />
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
              <ProviderRow key={r.id} row={r} index={i} count={rows.length} busy={busy} locked={locked} />
            ))}
          </tbody>
        </table>
        {!overview && <p role="status">{format("L_AI_LOGIN_CHECKING")}</p>}
        <Lines keys={HINTS} />
        <UsageSettings />
        <div className={styles.foot}>
          <button type="button" data-testid="recheck" className={styles.btn} disabled={busy} onClick={() => void recheck()}>
            {format("L_AI_RECHECK")}
          </button>
          <button type="button" data-testid="close" className={styles.btn} onClick={onClose}>
            {format("L_CLOSE")}
          </button>
        </div>
      </div>
    </div>
  );
}
