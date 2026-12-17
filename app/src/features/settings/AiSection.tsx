import { useEffect, type ReactNode } from "react";
import type { settings } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { clearError, recheck, refreshModels, useAiOverview } from "./aiStore";
import { DefaultAiPick } from "./DefaultAiPick";
import { FreeCard } from "./FreeCard";
import { KeyCard } from "./KeyCard";
import styles from "./Settings.module.css";
import { SubCard } from "./SubCard";
import cards from "./SubCard.module.css";
import { UsageSettings } from "./usage/UsageSettings";

/** 절 맨 위 소개, 한 줄에 한 문장. */
const INTRO = ["L_AI_HINT_RUN", "L_AI_HINT_LIMIT"];

type GroupProps = { title: string; intro?: string; foot?: string; children: ReactNode };

/** 연결 묶음 하나: 제목(+소개)·카드 목록 상자·아래 안내. */
const Group = ({ title, intro, foot, children }: GroupProps) => (
  <section className={cards.subs}>
    <div>
      <h3>{format(title)}</h3>
      {intro && <small className={styles.sub}>{format(intro)}</small>}
    </div>
    <ul className={cards.box}>{children}</ul>
    {foot && <small className={styles.sub}>{format(foot)}</small>}
  </section>
);

/** 설정 창 `AI` 절(F12·F22): 기본 AI 칸·구독 카드(우선순위 순)·API 키 카드·OpenRouter 카드·사용량 묶음. 상태는 aiStore(백엔드 AiOverview)를 표시만 한다. */
export function AiSection() {
  const { overview, busy, error } = useAiOverview();

  // 절이 열릴 때마다 지난 오류를 지우고(창을 닫았다 다시 열면 오류가 보이지 않음) 모델 목록을 새로 고친다(F2).
  // shortcut: 개요를 받기 전·구독 확인 중에 열면 그때 direct 인 연결만 새로 고침, 그 연결들은 칩 팝업을 열 때 다시 부름.
  useEffect(() => {
    clearError();
    void refreshModels();
  }, []);

  const subs = overview ? overview.order.flatMap((id) => overview.conns.filter((c) => c.id === id).map((conn) => ({ id, conn }))) : [];
  // 암호 저장소는 하나라 키링이 잠겼으면 모든 키·OpenRouter 카드의 조작이 막힌다(백엔드 overview.keyLocked).
  const of = (group: settings.ConnRow["group"]) =>
    (overview?.conns ?? [])
      .filter((c) => c.group === group)
      .map((conn) => ({ conn, busy, locked: overview?.keyLocked ?? false, listFailed: overview?.modelsFailed.includes(conn.id) ?? false }));
  const keys = of("key");
  const free = of("free");
  return (
    <div className={styles.section} data-testid="aiSection">
      <div className={cards.head}>
        <div>
          {INTRO.map((k) => (
            <p key={k}>{format(k)}</p>
          ))}
        </div>
        <button type="button" data-testid="recheck" className={styles.btn} disabled={busy} onClick={() => void recheck()}>
          {format("L_AI_RECHECK")}
        </button>
      </div>
      {error && (
        <p className={styles.err} role="alert">
          {formatError(error)}
        </p>
      )}
      {overview && <DefaultAiPick overview={overview} busy={busy} />}
      {subs.length > 0 && (
        <Group title="L_SUB_TITLE">
          {subs.map(({ id, conn }) => (
            <SubCard key={id} id={id} conn={conn} busy={busy} />
          ))}
        </Group>
      )}
      {keys.length > 0 && (
        <Group title="L_AI_KEY_TITLE" intro="L_AI_KEY_INTRO" foot="L_AI_KEY_STORE_HINT">
          {keys.map((p) => (
            <KeyCard key={p.conn.id} {...p} />
          ))}
        </Group>
      )}
      {free.length > 0 && (
        <Group title="L_AI_FREE_TITLE" intro="L_AI_FREE_INTRO">
          {free.map((p) => (
            <FreeCard key={p.conn.id} {...p} />
          ))}
        </Group>
      )}
      {!overview && <p role="status">{format("L_AI_LOGIN_CHECKING")}</p>}
      <UsageSettings />
    </div>
  );
}
