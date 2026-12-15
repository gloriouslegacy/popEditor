import { useEffect, useRef, type KeyboardEvent as ReactKeyboardEvent, type RefObject } from "react";

/** Tab 이 도는 대상: 쓸 수 있는 입력칸·선택·버튼과 tabindex 0 이상. */
const ITEMS = 'input:enabled, textarea:enabled, select:enabled, button:enabled, [tabindex]:not([tabindex^="-"]):not(:disabled)';

type Trap = { el: HTMLElement; escape: () => void };
const open: Trap[] = [];

/** 맨 안쪽 창 = 문서 순서로 가장 뒤. 창은 포털 없이 그려 안에 든 창·뒤에 그린 창이 위에 보인다. */
const top = () => open.reduce((a, b) => (a.el.compareDocumentPosition(b.el) & Node.DOCUMENT_POSITION_FOLLOWING ? b : a));

/** Esc 는 맨 안쪽 창을 닫고, Tab 은 그 창의 끝에서 반대쪽 끝으로 돈다. 포커스가 창 자체나 창 밖(-1)이어도 창 안 첫·끝으로 보낸다. */
function onKey(e: KeyboardEvent) {
  if ((e.key !== "Escape" && e.key !== "Tab") || open.length === 0) return;
  const { el, escape } = top();
  if (e.key === "Escape") return escape();
  const items = [...el.querySelectorAll<HTMLElement>(ITEMS)];
  const at = items.indexOf(document.activeElement as HTMLElement);
  if (at !== -1 && at !== (e.shiftKey ? 0 : items.length - 1)) return;
  e.preventDefault();
  items[e.shiftKey ? items.length - 1 : 0]?.focus();
}

/**
 * 창(ref)이 열린 동안 Tab·Esc 를 맨 안쪽 열린 창 하나만 받게 한다. 돌려준 onKeyDown 을 창 요소에 단다:
 * 안쪽 React 처리(메뉴 Esc 등)가 먼저 돌고, 여기서 멈춰 바깥 창·document 로 넘기지 않는다. 포커스가 모든 창 밖이면 document 에서 받는다.
 */
export function useFocusTrap(ref: RefObject<HTMLElement | null>, onEscape: () => void) {
  const escape = useRef(onEscape);
  useEffect(() => {
    escape.current = onEscape;
  });

  useEffect(() => {
    if (!ref.current) return;
    const trap = { el: ref.current, escape: () => escape.current() };
    if (open.push(trap) === 1) document.addEventListener("keydown", onKey);
    return () => {
      open.splice(open.indexOf(trap), 1);
      if (open.length === 0) document.removeEventListener("keydown", onKey);
    };
  }, [ref]);

  return (e: ReactKeyboardEvent) => {
    if (e.key !== "Escape" && e.key !== "Tab") return;
    e.stopPropagation();
    onKey(e.nativeEvent);
  };
}
