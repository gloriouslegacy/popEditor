import { useState } from "react";
import { log } from "../ipc";
import { Icon } from "../ui/Icon";
import { format } from "../ui/messages";
import { SCREENS, type ScreenId } from "./screens";
import styles from "./Sidebar.module.css";

interface SidebarProps {
  current: ScreenId;
  onSelect: (id: ScreenId) => void;
}

/** 메뉴 접힘을 기억하는 웹뷰 저장소 키. 값은 `open`·`min`, 그 밖은 펼침으로 본다. */
const MENU_KEY = "pe_menu";

function loadOpen(): boolean {
  try {
    return localStorage.getItem(MENU_KEY) !== "min";
  } catch (e) {
    log.warn(`menu state load failed cause=${String(e)}`);
    return true;
  }
}

function saveOpen(open: boolean): void {
  try {
    localStorage.setItem(MENU_KEY, open ? "open" : "min");
  } catch (e) {
    log.warn(`menu state save failed cause=${String(e)}`);
  }
}

/** 왼쪽 사이드바: 접기 버튼과 등록표 순서대로 화면 버튼. bottom 그룹(settings)은 아래로 민다(등록표 끝에 둔다). */
export function Sidebar({ current, onSelect }: SidebarProps) {
  const [open, setOpen] = useState(loadOpen);
  const toggle = () => {
    saveOpen(!open);
    setOpen(!open);
  };

  return (
    <nav className={open ? styles.sidebar : `${styles.sidebar} ${styles.min}`} aria-label={format("L_NAV")}>
      <button type="button" className={`${styles.item} ${styles.toggle}`} aria-expanded={open} onClick={toggle}>
        <Icon name="menu" />
        <span className={styles.name}>{format(open ? "L_MENU_COLLAPSE" : "L_MENU_EXPAND")}</span>
      </button>
      {SCREENS.map((s) => (
        <button
          key={s.id}
          type="button"
          className={s.group === "bottom" ? `${styles.item} ${styles.end}` : styles.item}
          aria-current={s.id === current ? "page" : undefined}
          onClick={() => onSelect(s.id)}
        >
          <Icon name={s.id} />
          <span className={styles.name}>{s.label}</span>
        </button>
      ))}
    </nav>
  );
}
