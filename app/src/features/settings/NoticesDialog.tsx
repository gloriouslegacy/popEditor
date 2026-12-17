import { useState } from "react";
import { app, asAppError, type AppError } from "../../ipc";
import { Modal } from "../../ui/Modal";
import { format, formatError } from "../../ui/messages";
import styles from "./Sections.module.css";

/** 정보 절 `오픈 소스` 묶음의 `오픈 소스 고지` 줄(F27): 읽기에 성공해야 창을 열고, 실패면 이 줄 아래 오류만 보인다. */
export function NoticesRow() {
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  const open = () => {
    setError(null);
    app.notices().then(setText, (e: unknown) => setError(asAppError(e, "app_notices", "settings")));
  };

  return (
    <li>
      <div>
        <span>{format("L_ABOUT_NOTICES")}</span>
        {error && (
          <small className={styles.err} role="alert">
            {formatError(error)}
          </small>
        )}
      </div>
      <button type="button" className={styles.link} onClick={open}>
        {format("L_ABOUT_NOTICES_VIEW")}
      </button>
      {text !== null && <NoticesDialog text={text} onClose={() => setText(null)} />}
    </li>
  );
}

/** 고지 창: 본문은 영어 원문 그대로, 읽기 전용. `pre` 에 tabIndex 를 줘 키보드로도 스크롤한다. */
function NoticesDialog({ text, onClose }: { text: string; onClose: () => void }) {
  return (
    <Modal title={format("L_ABOUT_NOTICES")} onClose={onClose} testId="noticesDialog" wide>
      <pre className={styles.notices} tabIndex={0}>
        {text}
      </pre>
      <div className={styles.actions}>
        <button type="button" className={styles.btn} onClick={onClose}>
          {format("L_CLOSE")}
        </button>
      </div>
    </Modal>
  );
}
