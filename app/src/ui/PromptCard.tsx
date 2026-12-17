import type { ComponentProps, KeyboardEvent, ReactNode, Ref } from "react";
import { Icon } from "./Icon";
import styles from "./PromptCard.module.css";

type Props = Omit<ComponentProps<"textarea">, "children"> & {
  top?: ReactNode;
  left?: ReactNode;
  max?: number;
  onSend: () => void;
  sendLabel: string;
  canSend: boolean;
  busy?: boolean;
  onStop: () => void;
  stopLabel: string;
  /** 오른쪽 보내기·멈춤 단추. */
  actionRef?: Ref<HTMLButtonElement>;
};

/** AI 입력 카드 틀(ui.md `AI 입력 카드`). textarea props·ref 는 그대로 넘기고, Enter = 보내기(보낼 수 없어도 줄바꿈 안 함)·Shift+Enter = 줄바꿈. */
export function PromptCard({
  top,
  left,
  max,
  onSend,
  sendLabel,
  canSend,
  busy = false,
  onStop,
  stopLabel,
  actionRef,
  onKeyDown,
  ...field
}: Props) {
  const keyDown = (e: KeyboardEvent<HTMLTextAreaElement>): void => {
    onKeyDown?.(e);
    // 229 = 조합 중 키(isComposing 을 안 채우는 환경). 스킬 팝업이 Enter 를 먹으면 defaultPrevented.
    if (e.defaultPrevented || e.key !== "Enter" || e.shiftKey) return;
    if (e.nativeEvent.isComposing || e.keyCode === 229) return;
    e.preventDefault();
    if (canSend && !busy) onSend();
  };
  const actionLabel = busy ? stopLabel : sendLabel;
  return (
    <div className={styles.card}>
      {top}
      <textarea {...field} className={styles.input} onKeyDown={keyDown} />
      <div className={styles.row}>
        <div className={styles.left}>{left}</div>
        {max !== undefined && (
          <small className={styles.count}>
            {String(field.value ?? "").length}/{max}
          </small>
        )}
        {/* 보내기·멈춤을 한 요소로 두어 busy 가 바뀌어도 포커스가 남는다. */}
        <button
          ref={actionRef}
          type="button"
          className={styles.send}
          aria-label={actionLabel}
          title={actionLabel}
          disabled={!busy && !canSend}
          onClick={busy ? onStop : onSend}
        >
          <Icon name={busy ? "stop" : "up"} />
        </button>
      </div>
    </div>
  );
}
