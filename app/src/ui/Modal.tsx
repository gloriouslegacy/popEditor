import { useEffect, useId, useRef, type ReactNode } from "react";
import styles from "./Modal.module.css";

/** 작은 모달 틀: 열리면 첫 입력칸·버튼으로 포커스(입력칸이면 글자 선택), 닫히면 연 버튼으로 돌려줌, Esc 로 onClose, Tab 은 안에서 돈다. */
export function Modal({ title, onClose, children, testId }: { title: string; onClose: () => void; children: ReactNode; testId: string }) {
  const titleId = useId();
  const modal = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  useEffect(() => {
    closeRef.current = onClose;
  });

  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    const first = modal.current?.querySelector<HTMLElement>("input, button");
    first?.focus();
    if (first instanceof HTMLInputElement) first.select();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeRef.current();
      if (e.key !== "Tab" || !modal.current) return;
      const items = [...modal.current.querySelectorAll<HTMLElement>("button:enabled, input:enabled")];
      const at = items.indexOf(document.activeElement as HTMLElement);
      const edge = e.shiftKey ? 0 : items.length - 1;
      if (at !== -1 && at !== edge) return;
      e.preventDefault();
      items[e.shiftKey ? items.length - 1 : 0]?.focus();
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      opener?.focus();
    };
  }, []);

  return (
    <div className={styles.backdrop}>
      <div ref={modal} className={styles.modal} role="dialog" aria-modal="true" aria-labelledby={titleId} data-testid={testId}>
        <h2 id={titleId}>{title}</h2>
        {children}
      </div>
    </div>
  );
}
