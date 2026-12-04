import type { ReactNode } from "react";
import styles from "./StatusBar.module.css";

interface StatusBarProps {
  /** 왼쪽: 저장·업데이트 상태 문구. */
  left: ReactNode;
  version: string;
  /** 오른쪽 AI 연결 배지 자리. shortcut: 지금은 호출부가 자리 문구를 넘긴다, F2 에서 settings 의 ConnBadge 로 교체. */
  connBadge: ReactNode;
}

/** 아래 상태줄: 왼쪽 상태 문구, 오른쪽 #connBadge·버전. */
export function StatusBar({ left, version, connBadge }: StatusBarProps) {
  return (
    <footer className={styles.statusBar}>
      <span className={styles.left} role="status" aria-live="polite">
        {left}
      </span>
      <span id="connBadge" data-testid="connBadge" className={styles.badge}>
        {connBadge}
      </span>
      <span>{version}</span>
    </footer>
  );
}
