import { useEffect } from "react";
import { format, formatError } from "../../ui/messages";
import { clearError, recheck, useAiOverview } from "./aiStore";
import { ProviderRow } from "./ProviderRow";
import styles from "./Settings.module.css";
import { SubCard } from "./SubCard";
import cards from "./SubCard.module.css";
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

/** 설정 창 `AI` 절(F2·F12): 구독 카드(우선순위 순)·옛 표(키·모델, F6 에서 카드로)·안내·사용량 묶음. 상태는 aiStore(백엔드 AiOverview)를 표시만 한다. */
export function AiSection() {
  const { overview, busy, error } = useAiOverview();

  // 절이 열릴 때마다 지난 오류를 지운다(창을 닫았다 다시 열면 오류가 보이지 않음).
  useEffect(() => {
    clearError();
  }, []);

  const rows = overview ? overview.order.flatMap((id) => overview.rows.filter((r) => r.id === id)) : [];
  // 암호 저장소는 하나라 한 행이라도 잠겼으면 모든 행의 키 저장·삭제가 막힌다(백엔드 규칙과 같음).
  const locked = rows.some((r) => r.keyLocked);
  const subs = overview ? overview.order.flatMap((id) => overview.conns.filter((c) => c.id === id).map((conn) => ({ id, conn }))) : [];
  return (
    <div className={styles.section} data-testid="aiSection">
      <div className={cards.head}>
        <Lines keys={INTRO} />
        <button type="button" data-testid="recheck" className={styles.btn} disabled={busy} onClick={() => void recheck()}>
          {format("L_AI_RECHECK")}
        </button>
      </div>
      {error && (
        <p className={styles.err} role="alert">
          {formatError(error)}
        </p>
      )}
      {subs.length > 0 && (
        <section className={cards.subs}>
          <h3>{format("L_SUB_TITLE")}</h3>
          <ul className={cards.box}>
            {subs.map(({ id, conn }, i) => (
              <SubCard key={id} id={id} conn={conn} index={i} count={subs.length} busy={busy} />
            ))}
          </ul>
        </section>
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
    </div>
  );
}
