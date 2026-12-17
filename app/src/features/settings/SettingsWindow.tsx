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
type Props = { onClose: () => void; section?: Section; focus?: "usage"; onUpdateFound: (info: Found) => void };

const SECTIONS: [Section, string][] = [
  ["ai", "L_SETTINGS_AI"],
  ["skills", "L_SETTINGS_SKILLS"],
  ["general", "L_SETTINGS_GENERAL"],
  ["about", "L_SETTINGS_ABOUT"],
];

/**
 * 큰 설정 창(F12): 왼쪽 절 목록 + 오른쪽 절 본문. 닫기 버튼·Esc 로 onClose, 열 때마다 `section`(기본 ai)부터 보인다.
 * `focus` 가 있으면 그 절 안 `data-focus` 묶음 제목을 보이게 스크롤하고 포커스한다(F26).
 */
export function SettingsWindow({ open, ...props }: Props & { open: boolean }) {
  return open ? <Window {...props} /> : null;
}

function Window({ onClose, section = "ai", focus, onUpdateFound }: Props) {
  const [current, setCurrent] = useState(section);
  const [focusAt] = useState(focus);
  const titleId = useId();
  const win = useRef<HTMLDivElement>(null);
  const onKeyDown = useFocusTrap(win, onClose);

  // 열리면 포커스를 창(또는 focus 묶음 제목)으로 옮기고, 닫히면 연 버튼으로 돌려준다.
  // 자식 effect 가 먼저 돌아 자식이 포커스를 잡아도 여기서 빼앗기므로 묶음 제목 포커스도 여기서 한다.
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    win.current?.focus();
    const target = focusAt && win.current?.querySelector<HTMLElement>(`[data-focus="${focusAt}"]`);
    if (target) {
      target.scrollIntoView({ block: "start" });
      target.focus();
    }
    return () => opener?.focus();
  }, [focusAt]);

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
