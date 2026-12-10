import { Icon } from "../ui/Icon";
import { format } from "../ui/messages";
import { SCREENS, type ScreenId } from "./screens";
import styles from "./TopNav.module.css";

interface TopNavProps {
  current: ScreenId;
  onSelect: (id: ScreenId) => void;
}

/** 제목줄 아래 가로 탭 줄: 등록표 순서대로 화면 버튼, bottom 그룹(settings)은 오른쪽 끝으로 민다. */
export function TopNav({ current, onSelect }: TopNavProps) {
  return (
    <nav className={styles.nav} aria-label={format("L_NAV")}>
      {SCREENS.map((s) => (
        <button
          key={s.id}
          type="button"
          className={s.group === "bottom" ? `${styles.item} ${styles.end}` : styles.item}
          aria-current={s.id === current ? "page" : undefined}
          onClick={() => onSelect(s.id)}
        >
          <Icon name={s.id} />
          {s.label}
        </button>
      ))}
    </nav>
  );
}
