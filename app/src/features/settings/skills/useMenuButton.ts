import { useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import styles from "./Skills.module.css";

/**
 * 단추 + 메뉴 하나: 열면 첫 항목으로, ↑↓ 로 돌고, Esc·고르기는 닫고 단추로, Tab·바깥 누르기는 닫기만. busy 면 열리지 않는다.
 * 단추 아래 창 공간이 메뉴 높이보다 작으면 위로 연다.
 */
export function useMenuButton(busy: boolean) {
  const [open, setOpen] = useState(false);
  const [up, setUp] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLUListElement>(null);
  const menuId = useId();
  const entries = () => [...(menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];

  useLayoutEffect(() => {
    if (!open || !trigger.current || !menu.current) return;
    const below = window.innerHeight - trigger.current.getBoundingClientRect().bottom;
    setUp(below < menu.current.getBoundingClientRect().height);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    entries()[0]?.focus();
    const onDoc = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, [open]);

  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };
  // 설정 창도 document 에서 Esc 를 받아 닫힌다. React 는 루트에서 먼저 받으므로 여기서 멈춰 메뉴만 닫는다.
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") e.stopPropagation();
    if (e.key === "Escape" || e.key === "Tab") return close();
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const list = entries();
    const at = list.indexOf(document.activeElement as HTMLElement);
    list[(at + (e.key === "ArrowDown" ? 1 : list.length - 1)) % list.length]?.focus();
  };

  return {
    open,
    wrapProps: { ref: wrap, className: styles.more, onKeyDown: open ? onKey : undefined },
    buttonProps: {
      ref: trigger,
      type: "button" as const,
      "aria-haspopup": "menu" as const,
      "aria-expanded": open,
      "aria-controls": open ? menuId : undefined,
      "aria-disabled": busy,
      onClick: () => !busy && setOpen(!open),
    },
    menuProps: { ref: menu, id: menuId, role: "menu", className: up ? `${styles.menu} ${styles.up}` : styles.menu },
    /** 메뉴 항목 onClick: 닫고 단추로 포커스를 돌린 뒤 실행. */
    pick: (run: () => void) => () => {
      close();
      run();
    },
  };
}
