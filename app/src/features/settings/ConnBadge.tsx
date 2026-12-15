import type { settings } from "../../ipc";
import { format } from "../../ui/messages";
import { useAiOverview } from "./aiStore";
import { connName, statusKey } from "./connText";
import styles from "./Settings.module.css";
import badgeStyles from "./ConnBadge.module.css";

export { statusKey };

type Lamp = settings.AiOverview["connBadge"]["dots"][number]["lamp"];

const Dot = ({ lamp }: { lamp: Lamp }) => (
  <i data-testid="connBadgeDot" className={`${styles.dot} ${styles[lamp]}`} aria-hidden="true" />
);

function leadText(ov: settings.AiOverview): string {
  if (ov.connBadge.state === "conn" && ov.auto) return format("L_AI_BADGE_PROVIDER", { provider: connName(ov.auto) });
  return format(ov.connBadge.state === "none" ? "L_AI_BADGE_NONE" : "L_AI_BADGE_CHECKING");
}

/** 상태줄 AI 배지(F12): `AI: <자동 대상>`·`AI: 없음`·`AI: 확인 중` + 구독 3개 점(우선순위 순, 색은 카드 lamp)·연결 이름·상태 글자.
 * 백엔드 connBadge 를 표시만 한다. 첫 응답 전에는 확인 중 글자와 회색 점 하나. 클릭 → onClick(설정 창). */
export function ConnBadge({ onClick }: { onClick: () => void }) {
  const { overview } = useAiOverview();
  if (!overview) {
    return (
      <button type="button" className={badgeStyles.btn} onClick={onClick}>
        <span>
          <Dot lamp="gray" />
          {format("L_AI_BADGE_CHECKING")}
        </span>
      </button>
    );
  }
  return (
    <button type="button" className={badgeStyles.btn} onClick={onClick}>
      <span>{leadText(overview)}</span>
      {overview.connBadge.dots.map(({ id, lamp }) => {
        const conn = overview.conns.find((c) => c.id === id);
        return (
          <span key={id}>
            <Dot lamp={lamp} />
            {conn ? `${connName(id)} ${format(statusKey(conn))}` : connName(id)}
          </span>
        );
      })}
    </button>
  );
}
