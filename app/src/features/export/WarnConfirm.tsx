import { format, type MessageParams } from "../../ui/messages";
import { Modal } from "../../ui/Modal";
import styles from "./Export.module.css";

type Props = {
  /** 보일 경고(문구 키 + params). 화면 언어가 바뀌어도 맞게 그릴 때 format. */
  warnings: { code: string; params?: MessageParams }[];
  onConfirm: () => void;
  /** 취소·Esc. */
  onCancel: () => void;
};

/** 내보내기 전 경고 확인창(F9 "경고 배지가 있으면 확인창 후 진행"). 첫 포커스는 취소. */
export function WarnConfirm({ warnings, onConfirm, onCancel }: Props) {
  return (
    <Modal title={format("L_EXPORT_WARN_TITLE")} onClose={onCancel} testId="warnConfirm">
      <p>{format("I_EXPORT_WARN_CONFIRM")}</p>
      <ul className={styles.warnList} data-testid="warnList">
        {warnings.map((w, i) => (
          <li key={i}>{format(w.code, w.params)}</li>
        ))}
      </ul>
      <div className={styles.actions}>
        <button type="button" className={styles.btn} onClick={onCancel}>
          {format("L_CANCEL")}
        </button>
        <button type="button" className={styles.primary} onClick={onConfirm}>
          {format("L_EXPORT_WARN_GO")}
        </button>
      </div>
    </Modal>
  );
}
