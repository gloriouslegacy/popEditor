import { useState } from "react";
import { log, toAppError, update, type AppError } from "../ipc";
import { format, formatError } from "../ui/messages";
import styles from "./UpdateBar.module.css";

/** 제목줄 아래 업데이트 알림줄(F1·R4). "나중에" 는 이번 실행 동안 숨긴다. */
export function UpdateBar({ version }: { version: string }) {
  const [hidden, setHidden] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<AppError | null>(null);

  if (hidden) return null;

  // 성공하면 앱이 재시작되므로 버튼은 꺼진 채 둔다. 실패는 어떤 오류든 문구로 보이고(AppError 아니면 E_IPC, 그때만 앱 로그 한 줄) 버튼을 다시 켠다.
  const install = async () => {
    setError(null);
    setInstalling(true);
    try {
      await update.install();
    } catch (e) {
      const err = toAppError(e, "update_install");
      if (err !== e) log.error("update_install E_IPC");
      setError(err);
      setInstalling(false);
    }
  };

  return (
    <div className={styles.updateBar} role="status">
      <span className={error ? styles.error : undefined}>{error ? formatError(error) : format("I_UPDATE_AVAILABLE", { version })}</span>
      <button type="button" className={`${styles.btn} ${styles.primary}`} disabled={installing} onClick={install}>
        {format("L_UPDATE_NOW")}
      </button>
      <button type="button" className={styles.btn} disabled={installing} onClick={() => setHidden(true)}>
        {format("L_UPDATE_LATER")}
      </button>
    </div>
  );
}
