import { useEffect, useId, useRef, useState } from "react";
import type { update } from "../../ipc";
import { useFocusTrap } from "../../ui/focusTrap";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { AboutSection } from "./AboutSection";
import { AiSection } from "./AiSection";
import { GeneralSection } from "./GeneralSection";
import styles from "./SettingsWindow.module.css";
import { SkillsSection } from "./skills/SkillsSection";

type Section = "ai" | "skills" | "general" | "about";
type Found = Extract<update.UpdateCheck, { status: "available" }>;
type Props = { onClose: () => void; section?: Section; onUpdateFound: (info: Found) => void };

const SECTIONS: [Section, string][] = [
  ["ai", "L_SETTINGS_AI"],
  ["skills", "L_SETTINGS_SKILLS"],
  ["general", "L_SETTINGS_GENERAL"],
  ["about", "L_SETTINGS_ABOUT"],
];

/** 큰 설정 창(F12): 왼쪽 절 목록 + 오른쪽 절 본문. 닫기 버튼·Esc 로 onClose, 열 때마다 `section`(기본 ai)부터 보인다. */
export function SettingsWindow({ open, ...props }: Props & { open: boolean }) {
  return open ? <Window {...props} /> : null;
}

function Window({ onClose, section = "ai", onUpdateFound }: Props) {
  const [current, setCurrent] = useState(section);
  const titleId = useId();
  const win = useRef<HTMLDivElement>(null);
  const onKeyDown = useFocusTrap(win, onClose);

  // 열리면 포커스를 창으로 옮기고, 닫히면 연 버튼으로 돌려준다.
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    win.current?.focus();
    return () => opener?.focus();
  }, []);

  const label = SECTIONS.find(([id]) => id === current)![1];
  return (
    <div className={styles.veil}>
      <div
        ref={win}
        tabIndex={-1}
        className={styles.win}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        data-testid="settings"
        onKeyDown={onKeyDown}
      >
        <div className={styles.head}>
          <h2 id={titleId}>{format("L_SCREEN_SETTINGS")}</h2>
          <button type="button" data-testid="close" className={styles.close} aria-label={format("L_CLOSE")} onClick={onClose}>
            <Icon name="close" />
          </button>
        </div>
        <nav className={styles.nav} aria-label={format("L_SETTINGS_NAV")}>
          {SECTIONS.map(([id, key]) => (
            <button key={id} type="button" aria-current={id === current ? "page" : undefined} onClick={() => setCurrent(id)}>
              {format(key)}
            </button>
          ))}
        </nav>
        <div className={styles.main}>
          <h3 className={styles.title}>{format(label)}</h3>
          <div className={styles.scroll}>
            {current === "ai" && <AiSection />}
            {current === "skills" && <SkillsSection />}
            {current === "general" && <GeneralSection />}
            {current === "about" && <AboutSection onUpdateFound={onUpdateFound} />}
          </div>
        </div>
      </div>
    </div>
  );
}
