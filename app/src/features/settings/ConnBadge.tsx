import type { ProviderRowDto } from "../../ipc";
import { format } from "../../ui/messages";
import { useAiOverview } from "./aiStore";
import styles from "./Settings.module.css";
import badgeStyles from "./ConnBadge.module.css";

const UNUSABLE: Record<NonNullable<ProviderRowDto["unusableReason"]>, string> = {
  notInstalled: "L_AI_STATUS_NOT_INSTALLED",
  keyMissing: "L_AI_STATUS_KEY_MISSING",
  keyLocked: "L_AI_STATUS_KEY_LOCKED",
  checkFailed: "L_AI_STATUS_CHECK_FAILED",
  expired: "L_AI_STATUS_EXPIRED",
  loggedOut: "L_AI_STATUS_LOGGED_OUT",
  freePlan: "L_AI_STATUS_FREE_PLAN",
};

/** 점 옆 상태 글자의 카탈로그 키(배지·설정 창 공통). 첫 확인이 끝난 행에만 쓴다. */
export const statusKey = ({ unusableReason }: ProviderRowDto): string =>
  unusableReason ? UNUSABLE[unusableReason] : "L_AI_STATUS_USABLE";

const Dot = ({ color }: { color: ProviderRowDto["dot"] }) => (
  <i data-testid="connBadgeDot" className={`${styles.dot} ${styles[color]}`} aria-hidden="true" />
);

/** 상태줄 AI 배지(F2): 기본 제공자와 제공자별 점·상태 글자. 백엔드 AiOverview 를 표시만 한다. 클릭 → onClick(설정 모달). */
export function ConnBadge({ onClick }: { onClick: () => void }) {
  const { overview } = useAiOverview();
  if (!overview || overview.badge === "checking") {
    return (
      <button type="button" className={badgeStyles.btn} onClick={onClick}>
        <span>
          <Dot color="gray" />
          {format("L_AI_BADGE_CHECKING")}
        </span>
      </button>
    );
  }
  const main = overview.rows.find((r) => r.id === overview.defaultProvider);
  return (
    <button type="button" className={badgeStyles.btn} onClick={onClick}>
      <span>{main ? format("L_AI_BADGE_PROVIDER", { provider: main.displayName }) : format("L_AI_BADGE_NONE")}</span>
      {overview.rows.map((r) => (
        <span key={r.id}>
          <Dot color={r.dot} />
          {r.displayName} {format(statusKey(r))}
        </span>
      ))}
    </button>
  );
}
