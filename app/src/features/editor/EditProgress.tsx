import { useEffect, useRef } from "react";
import { format } from "../../ui/messages";
import styles from "./Chat.module.css";

interface Props {
  /** 시작부터 센 경과 초(작업 훅이 센다). */
  sec: number;
  onCancel: () => void;
}

/** AI 수정 진행(F7 출력): 경과 초 + 취소. 단계·막대는 없다(generate ProgressPanel 과 다름). */
export function EditProgress({ sec, onCancel }: Props) {
  const cancelBtn = useRef<HTMLButtonElement>(null);
  // 보내기가 꺼지며 잃는 포커스를 취소로 옮긴다(붙을 때 한 번).
  useEffect(() => cancelBtn.current?.focus(), []);
  return (
    <div className={styles.progress} data-testid="edit-progress">
      <span role="status">{format("L_EDIT_WORKING")}</span>
      <span className={styles.time}>{format("L_GEN_ELAPSED", { sec })}</span>
      <button ref={cancelBtn} type="button" className={styles.btn} onClick={onCancel}>
        {format("L_CANCEL")}
      </button>
    </div>
  );
}
