import type { settings } from "../../ipc";
import { format } from "../../ui/messages";
import { aiLead } from "./aiLead";
import { useAiOverview } from "./aiStore";
import { shortName, statusKey } from "./connText";
import styles from "./Settings.module.css";
import badgeStyles from "./ConnBadge.module.css";

type Conn = settings.ConnRow;

/** label 이 있으면 상태 글자를 가진 그림(버튼 접근 이름에 들어감), 없으면 꾸밈. */
const Dot = ({ lamp, label }: { lamp: NonNullable<Conn["lamp"]>; label?: string }) => (
  <i
    data-testid="connBadgeDot"
    className={`${styles.dot} ${styles[lamp]}`}
    {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })}
  />
);

/** 배지에 보일 연결된 것(F12): 구독은 `연결됨` 만(우선순위 순), 키·OpenRouter 는 읽을 수 있는 키가 있는 것(direct, 표 순서). */
function linked(ov: settings.AiOverview): Conn[] {
  const rank = (c: Conn) => (c.group === "sub" ? ov.order.indexOf(c.id as settings.SubId) : ov.order.length);
  return ov.conns.filter((c) => (c.group === "sub" ? c.state === "connected" : c.direct)).sort((a, b) => rank(a) - rank(b));
}

/** 배지 앞 글자(F22): 확인 중 / 기본 AI 가 있으면 늘 그 이름(못 쓰면 상태 점 + title 상태 글자) /
 * 기본 AI 없이 쓸 수 있는 연결이 있으면 `기본 AI 없음` / 둘 다 없으면 회색 점 + `AI 연결 안 됨`. bare = 연결된 것 점이 없음. */
function Lead({ ov, bare }: { ov: settings.AiOverview | null; bare: boolean }) {
  const lead = aiLead(ov);
  if (lead === "checking") {
    return (
      <span>
        {bare && <Dot lamp="gray" />}
        {format("L_AI_BADGE_CHECKING")}
      </span>
    );
  }
  const def = ov?.conns.find((c) => c.id === ov.default);
  if (def) {
    const status = def.direct ? undefined : format(statusKey(def));
    return (
      <span title={status}>
        {status && <Dot lamp={def.lamp ?? "gray"} label={status} />}
        {format("L_AI_BADGE_DEFAULT", { provider: shortName(def) })}
      </span>
    );
  }
  if (lead === "noDefault") return <span>{format("L_AI_NO_DEFAULT")}</span>;
  return (
    <span>
      <Dot lamp="gray" />
      {format("L_AI_BADGE_NO_AI")}
    </span>
  );
}

/** 상태줄 AI 배지(F22): 앞 글자 + 연결된 것만 점·이름. 클릭 → onClick(설정 창 AI 절). */
export function ConnBadge({ onClick }: { onClick: () => void }) {
  const { overview: ov } = useAiOverview();
  const conns = ov ? linked(ov) : [];
  return (
    <button type="button" className={badgeStyles.btn} onClick={onClick}>
      <Lead ov={ov} bare={conns.length === 0} />
      {conns.map((c) => (
        <span key={c.id}>
          <Dot lamp={c.lamp ?? "green"} />
          {shortName(c)}
        </span>
      ))}
    </button>
  );
}
