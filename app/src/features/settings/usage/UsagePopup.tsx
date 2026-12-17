import { useEffect, useLayoutEffect, useRef } from "react";
import type { settings } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { ProviderLogo } from "./ProviderLogo";
import { popupEntry, type PopupWindow } from "./view";
import styles from "./Usage.module.css";

type Provider = settings.UsageProvider;

/** 사용량 페이지 링크의 대상 이름. 주소는 백엔드만 안다. */
export type UsageLink = "usage:anthropic" | "usage:openai" | "usage:google";

const PROVIDER_NAME: Record<Provider, string> = {
  claude: "L_CONN_CLAUDE",
  codex: "L_CONN_CODEX",
  agy: "L_CONN_AGY",
  openrouter: "L_CONN_OPENROUTER",
};

const LINK_NAME: Record<UsageLink, string> = {
  "usage:anthropic": "L_CONN_ANTHROPIC",
  "usage:openai": "L_CONN_OPENAI",
  "usage:google": "L_CONN_GOOGLE",
};

/** 창 오른쪽 끝과 팝업 사이 여백(px). */
const EDGE = 12;

type RefreshProps = {
  refreshing: boolean;
  onRefresh: () => void;
};

/** 조회 중에도 포커스를 잃지 않게 disabled 대신 aria-disabled 로 막는다. */
export function RefreshButton({ refreshing, onRefresh, ...rest }: RefreshProps & { className?: string; title?: string; "data-fit"?: string }) {
  return (
    <button
      {...rest}
      type="button"
      className={`${styles.refresh} ${rest.className ?? ""}`}
      aria-label={format("L_AI_USAGE_REFRESH")}
      aria-disabled={refreshing}
      onClick={refreshing ? undefined : onRefresh}
    >
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M13.25 8A5.25 5.25 0 1 1 11.5 4.1M11.75 1.5v2.75H9" />
      </svg>
    </button>
  );
}

function WindowRow({ window: w, remaining }: { window: PopupWindow; remaining: boolean }) {
  return (
    <div className={`${styles.win} ${styles[w.level] ?? ""}`}>
      <span>{w.label}</span>
      <span className={styles.bar}>
        <span style={{ width: `${w.bar}%` }} />
      </span>
      <span className={`${styles.pct} ${remaining ? styles.left : ""}`}>{w.text}</span>
      {w.reset !== null && <span className={styles.sub}>{w.reset}</span>}
    </div>
  );
}

export type UsageData = RefreshProps & {
  /** 보일 연결(view 의 shownProviders). */
  providers: readonly Provider[];
  /** 연결마다 마지막 응답. 없는 연결은 첫 조회 중이다. */
  rows: Partial<Record<Provider, settings.UsageRow>>;
  prefs: settings.UsagePrefs;
  links: readonly UsageLink[];
  onOpenLink: (link: UsageLink) => void;
  /** 바닥 `표시 설정` 링크. 없으면 링크를 그리지 않는다. */
  onOpenSettings?: () => void;
  now: number;
};

/** 상태줄 위로 열리는 `AI 사용량` 팝업. 열고 닫기는 UsageBar 가 한다. */
export function UsagePopup({ providers, rows, prefs, links, now, refreshing, onRefresh, onOpenLink, onOpenSettings }: UsageData) {
  const pop = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = pop.current!;
    const start = el.parentElement!.getBoundingClientRect().left;
    el.style.left = `${Math.min(0, window.innerWidth - EDGE - el.offsetWidth - start)}px`;
  });
  useEffect(() => pop.current!.focus(), []);

  return (
    <div ref={pop} id="usagePop" role="dialog" aria-labelledby="usageTitle" tabIndex={-1} className={styles.pop}>
      <div className={styles.head}>
        <h2 id="usageTitle">{format("L_AI_USAGE_TITLE")}</h2>
        {providers.length > 0 && <RefreshButton refreshing={refreshing} onRefresh={onRefresh} title={format("L_AI_USAGE_REFRESH")} />}
      </div>
      {providers.length > 0 && (
        <ul id="usageList" className={styles.list}>
          {providers.map((p) => {
            const { windows, note, warn } = popupEntry(p, rows[p], prefs, now);
            return (
              <li key={p}>
                <div className={styles.who}>
                  <ProviderLogo provider={p} />
                  <b>{format(PROVIDER_NAME[p])}</b>
                  {rows[p]?.plan && <span className={styles.sub}>{rows[p].plan}</span>}
                </div>
                {windows.map((w) => (
                  <WindowRow key={w.label} window={w} remaining={prefs.usageDisplay === "remaining"} />
                ))}
                <span className={`${styles.sub} ${styles.note}`}>
                  {warn && <Icon name="warning" />}
                  {note}
                </span>
              </li>
            );
          })}
        </ul>
      )}
      {(links.length > 0 || onOpenSettings) && (
        <div id="usageLinks" className={styles.links}>
          {links.map((link) => (
            <button key={link} type="button" onClick={() => onOpenLink(link)}>
              {format("L_AI_USAGE_LINK", { name: format(LINK_NAME[link]) })}
            </button>
          ))}
          {onOpenSettings && (
            <button type="button" className={styles.settings} onClick={onOpenSettings}>
              {format("L_AI_USAGE_SETTINGS")}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
