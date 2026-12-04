import { format } from "../ui/messages";
import { SCREENS, type ScreenId } from "./screens";
import styles from "./Sidebar.module.css";

interface SidebarProps {
  current: ScreenId;
  onSelect: (id: ScreenId) => void;
}

/** 왼쪽 사이드바: 등록표 순서대로 화면 버튼. bottom 그룹(settings)은 아래로 민다(등록표 끝에 둔다). */
export function Sidebar({ current, onSelect }: SidebarProps) {
  return (
    <nav className={styles.sidebar} aria-label={format("L_NAV")}>
      {SCREENS.map((s) => (
        <button
          key={s.id}
          type="button"
          className={s.group === "bottom" ? `${styles.item} ${styles.end}` : styles.item}
          aria-current={s.id === current ? "page" : undefined}
          onClick={() => onSelect(s.id)}
        >
          <span className={styles.icon} aria-hidden="true">
            {s.icon}
          </span>
          <span>{format(s.labelKey)}</span>
        </button>
      ))}
    </nav>
  );
}
