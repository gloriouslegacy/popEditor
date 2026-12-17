import { format } from "../../ui/messages";
import styles from "./Chat.module.css";

/** AI 수정 진행(F7 출력·F21): 경과 초만. 멈춤은 입력 카드의 보내기 자리에 있다. */
export function EditProgress({ sec }: { sec: number }) {
  return (
    <div className={styles.progress} data-testid="edit-progress">
      <span role="status">{format("L_EDIT_WORKING")}</span>
      <span className={styles.time}>{format("L_GEN_ELAPSED", { sec })}</span>
    </div>
  );
}
