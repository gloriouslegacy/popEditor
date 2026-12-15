import { useEffect, useId, useRef, type ReactNode } from "react";
import { useFocusTrap } from "./focusTrap";
import styles from "./Modal.module.css";

type Props = { title: string; onClose: () => void; children: ReactNode; testId: string; wide?: boolean };

/** 작은 모달 틀(`wide` 면 넓은 창): 열리면 첫 입력칸·버튼으로 포커스(입력칸이면 글자 선택), 닫히면 연 버튼으로 돌려줌, Esc 로 onClose, Tab 은 안에서 돈다. */
export function Modal({ title, onClose, children, testId, wide = false }: Props) {
  const titleId = useId();
  const modal = useRef<HTMLDivElement>(null);
  const onKeyDown = useFocusTrap(modal, onClose);

  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    const first = modal.current?.querySelector<HTMLElement>("input, button");
    first?.focus();
    if (first instanceof HTMLInputElement) first.select();
    return () => opener?.focus();
  }, []);

  return (
    <div className={styles.backdrop}>
      <div
        ref={modal}
        className={wide ? `${styles.modal} ${styles.wide}` : styles.modal}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        data-testid={testId}
        onKeyDown={onKeyDown}
      >
        <h2 id={titleId}>{title}</h2>
        {children}
      </div>
    </div>
  );
}
