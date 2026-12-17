import type { ReactNode } from "react";
import { useStatusTarget } from "../ui/statusSlot";
import styles from "./StatusBar.module.css";

interface StatusBarProps {
  /** 왼쪽: 저장·업데이트 상태 문구. */
  left: ReactNode;
  version: string;
  /** 배지 왼쪽 AI 사용량 묶음 자리(AppFrame 이 settings 의 UsageStatus 를 넘긴다). */
  usage?: ReactNode;
  /** 오른쪽 AI 연결 배지 자리(AppFrame 이 settings 의 ConnBadge 를 넘긴다). */
  connBadge: ReactNode;
}

/** 아래 상태줄: 왼쪽 상태 문구·화면 자리, 오른쪽 사용량·#connBadge·버전·화면 자리. */
export function StatusBar({ left, version, usage, connBadge }: StatusBarProps) {
  const leftSlot = useStatusTarget("left");
  const rightSlot = useStatusTarget("right");
  return (
    <footer className={styles.statusBar}>
      <span className={styles.left} role="status" aria-live="polite">
        {left}
        <span ref={leftSlot} className={styles.slot} />
      </span>
      {usage}
      <span id="connBadge" data-testid="connBadge" className={styles.badge}>
        {connBadge}
      </span>
      <span>{version}</span>
      <span ref={rightSlot} className={`${styles.slot} ${styles.right}`} />
    </footer>
  );
}
