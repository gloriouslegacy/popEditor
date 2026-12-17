import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

export type StatusSide = "left" | "right";
type Hosts = Record<StatusSide, HTMLElement | null>;

const NO_HOSTS: Hosts = { left: null, right: null };
const SlotContext = createContext<{ hosts: Hosts; setHost: (side: StatusSide, el: HTMLElement | null) => void }>({
  hosts: NO_HOSTS,
  setHost: () => undefined,
});

/** 상태줄 자리 묶음: 상태줄(자리 span)과 화면(자리에 넣는 쪽)을 함께 감싼다. DOM 을 만들지 않는다. */
export function StatusSlots({ children }: { children: ReactNode }) {
  const [hosts, setHosts] = useState<Hosts>(NO_HOSTS);
  const setHost = useCallback(
    (side: StatusSide, el: HTMLElement | null) => setHosts((h) => (h[side] === el ? h : { ...h, [side]: el })),
    [],
  );
  const value = useMemo(() => ({ hosts, setHost }), [hosts, setHost]);
  return <SlotContext.Provider value={value}>{children}</SlotContext.Provider>;
}

/** 상태줄이 자리 요소에 거는 ref 콜백. StatusSlots 밖이면 아무 일도 하지 않는다. */
export function useStatusTarget(side: StatusSide) {
  const { setHost } = useContext(SlotContext);
  return useCallback((el: HTMLElement | null) => setHost(side, el), [setHost, side]);
}

/** 화면이 상태줄 자리에 내용을 넣는다. 화면이 언마운트되면 함께 사라지고, 자리가 없으면 그리지 않는다. */
export function StatusSlot({ side, children }: { side: StatusSide; children: ReactNode }) {
  const host = useContext(SlotContext).hosts[side];
  return host ? createPortal(children, host) : null;
}
