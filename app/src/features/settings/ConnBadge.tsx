import type { settings } from "../../ipc";
import { format } from "../../ui/messages";
import { useAiOverview } from "./aiStore";
import { connName, shortName } from "./connText";
import styles from "./Settings.module.css";
import badgeStyles from "./ConnBadge.module.css";

type Conn = settings.ConnRow;

const Dot = ({ lamp }: { lamp: NonNullable<Conn["lamp"]> }) => (
  <i data-testid="connBadgeDot" className={`${styles.dot} ${styles[lamp]}`} aria-hidden="true" />
);

/** 배지에 보일 연결된 것(F12): 구독은 `연결됨` 만(우선순위 순), 키·OpenRouter 는 읽을 수 있는 키가 있는 것(direct, 표 순서). */
function linked(ov: settings.AiOverview): Conn[] {
  const rank = (c: Conn) => (c.group === "sub" ? ov.order.indexOf(c.id as settings.SubId) : ov.order.length);
  return ov.conns.filter((c) => (c.group === "sub" ? c.state === "connected" : c.direct)).sort((a, b) => rank(a) - rank(b));
}

/** 상태줄 AI 배지(F12): `기본 AI: <자동 대상>`(구독 없으면 생략) + 연결된 것만 점·이름.
 * 연결이 하나도 없으면 회색 점 + `AI 연결 안 됨`, 첫 확인 전·확인 중이면 `AI: 확인 중`. 클릭 → onClick(설정 창 AI 절). */
export function ConnBadge({ onClick }: { onClick: () => void }) {
  const { overview: ov } = useAiOverview();
  const checking = !ov || ov.connBadge.state === "checking";
  const conns = ov ? linked(ov) : [];
  const lead = checking ? (
    <span>{format("L_AI_BADGE_CHECKING")}</span>
  ) : (
    ov.auto && <span title={format("L_AI_BADGE_DEFAULT_HINT")}>{format("L_AI_BADGE_DEFAULT", { provider: connName(ov.auto) })}</span>
  );
  return (
    <button type="button" className={badgeStyles.btn} onClick={onClick}>
      {conns.length === 0 ? (
        <span>
          <Dot lamp="gray" />
          {format(checking ? "L_AI_BADGE_CHECKING" : "L_AI_BADGE_NO_AI")}
        </span>
      ) : (
        lead
      )}
      {conns.map((c) => (
        <span key={c.id}>
          <Dot lamp={c.lamp ?? "green"} />
          {shortName(c)}
        </span>
      ))}
    </button>
  );
}
