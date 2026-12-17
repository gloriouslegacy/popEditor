import { useId, useState, type ReactNode } from "react";
import { Icon, type IconName } from "./Icon";
import styles from "./AiPanel.module.css";

type Props = {
  title: string;
  icon: IconName;
  foldLabel: string;
  unfoldLabel: string;
  children: ReactNode;
  footer: ReactNode;
};

/** 시안 생성·편집기의 왼쪽 AI 패널 틀(ui.md `AI 패널`). 접힘은 저장하지 않는다. */
export function AiPanel({ title, icon, foldLabel, unfoldLabel, children, footer }: Props) {
  const [folded, setFolded] = useState(false);
  const titleId = useId();
  const contentId = useId();
  const label = folded ? unfoldLabel : foldLabel;
  return (
    <section
      className={`${styles.panel} ${folded ? styles.folded : ""}`}
      aria-labelledby={titleId}
    >
      <div className={styles.head}>
        <span className={styles.headIcon} hidden={folded}>
          <Icon name={icon} />
        </span>
        <h2 id={titleId} className={folded ? "vh" : styles.title}>
          {title}
        </h2>
        <button
          type="button"
          className={styles.fold}
          aria-expanded={!folded}
          aria-controls={contentId}
          aria-label={label}
          title={label}
          onClick={() => setFolded((f) => !f)}
        >
          <Icon name="fold" />
        </button>
      </div>
      {/* hidden 으로 숨겨 접어도 입력칸에 쓴 글이 남는다. */}
      <div id={contentId} className={styles.content} hidden={folded}>
        <div className={styles.body}>{children}</div>
        <div className={styles.footer}>{footer}</div>
      </div>
    </section>
  );
}
