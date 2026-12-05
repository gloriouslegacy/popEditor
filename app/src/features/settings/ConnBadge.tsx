import { format } from "../../ui/messages";
import { useAiOverview } from "./aiStore";
import styles from "./Settings.module.css";
import badgeStyles from "./ConnBadge.module.css";

/** 상태줄 AI 배지(F2). 문구·점 색은 백엔드 AiOverview(badge·defaultProvider·행 dot)를 표시만 한다. 클릭 → onClick(설정 모달). */
export function ConnBadge({ onClick }: { onClick: () => void }) {
  const { overview } = useAiOverview();
  const row = overview?.badge === "provider" ? overview.rows.find((r) => r.id === overview.defaultProvider) : undefined;
  const label = row
    ? format("L_AI_BADGE_PROVIDER", { provider: row.displayName })
    : format(overview?.badge === "none" ? "L_AI_BADGE_NONE" : "L_AI_BADGE_CHECKING");
  return (
    <button type="button" className={badgeStyles.btn} onClick={onClick}>
      <i data-testid="connBadgeDot" className={`${styles.dot} ${styles[row?.dot ?? "gray"]}`} aria-hidden="true" />
      {label}
    </button>
  );
}
