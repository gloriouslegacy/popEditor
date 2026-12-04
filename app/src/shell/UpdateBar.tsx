import { useState } from "react";
import { AppError, update } from "../ipc";
import { format, formatError } from "../ui/messages";
import styles from "./UpdateBar.module.css";

// shortcut: 버튼 문구가 카탈로그에 키가 없어 여기 모아 둔다, messages.ko.json 에 키가 생기면 format 으로 바꾼다.
const LABEL_NOW = "지금 재시작";
const LABEL_LATER = "나중에";

/** 제목줄 아래 업데이트 알림줄(F1·R4). "나중에" 는 이번 실행 동안 숨긴다. */
export function UpdateBar({ version }: { version: string }) {
  const [hidden, setHidden] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (hidden) return null;

  // 성공하면 앱이 재시작되므로 버튼은 비활성 그대로 둔다. 예상 못 한 오류(AppError 아님)는 잡지 않는다.
  const install = async () => {
    setInstalling(true);
    try {
      await update.install();
    } catch (e) {
      if (!(e instanceof AppError)) throw e;
      setError(formatError(e));
      setInstalling(false);
    }
  };

  return (
    <div className={styles.updateBar} role="status">
      <span className={error ? styles.error : undefined}>{error ?? format("I_UPDATE_AVAILABLE", { version })}</span>
      {" — "}
      <button type="button" className={`${styles.btn} ${styles.primary}`} disabled={installing} onClick={install}>
        {LABEL_NOW}
      </button>
      <button type="button" className={styles.btn} disabled={installing} onClick={() => setHidden(true)}>
        {LABEL_LATER}
      </button>
    </div>
  );
}
