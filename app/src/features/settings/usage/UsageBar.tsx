import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type FocusEvent, type KeyboardEvent, type MouseEvent } from "react";
import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { ProviderLogo } from "./ProviderLogo";
import { RefreshButton, UsagePopup, type UsageData } from "./UsagePopup";
import { groupLabel, keptChips, usageChips, type Chip } from "./view";
import styles from "./Usage.module.css";

/** 접힌 칩도 폭을 계속 재야 다시 펼 수 있어 자리만 빼고 남겨 둔다(포커스·화면 읽기에서는 빠짐). */
const FOLDED: CSSProperties = { position: "absolute", visibility: "hidden" };

/**
 * 잰 폭으로 앞쪽에 남길 칩 수를 정한다. 첫 알림은 그리기 전에 온다.
 * min-width 는 `+<n>` 만 남긴 폭이라, 왼쪽 상태 글자는 칩이 모두 접힌 뒤에야 줄어든다.
 */
function useFold(chips: readonly Chip[]) {
  const area = useRef<HTMLDivElement>(null);
  const [sizes, setSizes] = useState<ReadonlyMap<string, number>>(new Map());
  const ids = chips.map((c) => c.provider).join();
  useLayoutEffect(() => {
    const ro = new ResizeObserver((entries) => {
      const next = entries.map((e): [string, number] => [(e.target as HTMLElement).dataset.fit!, e.borderBoxSize[0].inlineSize]);
      setSizes((prev) => new Map([...prev, ...next]));
    });
    ro.observe(area.current!);
    area.current!.querySelectorAll("[data-fit]").forEach((el) => ro.observe(el));
    return () => ro.disconnect();
  }, [ids]);

  const width = (id: string) => sizes.get(id) ?? 0;
  const widths = chips.map((c) => width(c.provider));
  const fixed = width("label") + width("refresh");
  const more = width("more");
  const kept = keptChips(widths, more, (sizes.get("area") ?? Infinity) - fixed);
  return [area, kept, { minWidth: Math.ceil(fixed + more) }] as const;
}

/** 팝업 열고 닫기. 포커스가 묶음 안이거나 갈 곳이 없을 때만 누른 칩으로 돌린다(바깥 입력칸을 눌렀으면 그대로). */
function usePopup() {
  const [open, setOpen] = useState(false);
  const group = useRef<HTMLDivElement>(null);
  const opener = useRef<HTMLElement>(null);
  const close = useCallback(() => {
    const at = document.activeElement;
    setOpen(false);
    if (at && at !== document.body && !group.current?.contains(at)) return;
    opener.current?.focus();
    // 열린 동안 접히거나 사라진 칩은 포커스를 받지 못해 보이는 첫 단추로 보낸다.
    if (document.activeElement !== opener.current) {
      group.current?.querySelector<HTMLElement>('[aria-haspopup]:not([tabindex="-1"], [style*="hidden"])')?.focus();
    }
  }, []);
  const toggle = (e: MouseEvent<HTMLElement>) => {
    opener.current = e.currentTarget;
    if (open) close();
    else setOpen(true);
  };
  useEffect(() => {
    if (!open) return;
    const onDoc = (e: globalThis.MouseEvent) => {
      if (!group.current?.contains(e.target as Node)) close();
    };
    document.addEventListener("click", onDoc, true);
    return () => document.removeEventListener("click", onDoc, true);
  }, [open, close]);
  const handlers = {
    onKeyDown: (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !open) return;
      e.stopPropagation();
      close();
    },
    // Tab 으로 묶음을 벗어나면 닫기만 한다(포커스는 옮겨 가는 곳에 둔다).
    onBlur: (e: FocusEvent) => {
      if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) setOpen(false);
    },
  };
  return [group, open, toggle, handlers, close] as const;
}

function UsageGroup({ chips, label, onOpenSettings, ...data }: UsageData & { chips: readonly Chip[]; label: string }) {
  const [area, kept, areaStyle] = useFold(chips);
  const [group, open, toggle, handlers, close] = usePopup();
  const folded = chips.slice(kept);
  const more = format("L_AI_USAGE_MORE", { n: folded.length });
  const trigger = { type: "button", className: styles.flat, "aria-haspopup": "dialog", "aria-expanded": open, onClick: toggle } as const;

  return (
    <div ref={area} data-fit="area" className={styles.area} style={areaStyle}>
      <div ref={group} id="usage" className={styles.group} {...handlers}>
        {/* 칩이 있으면 칩이 같은 팝업을 열어 탭 자리를 겹치지 않는다. */}
        <button {...trigger} id="usageLabel" data-fit="label" tabIndex={chips.length > 0 ? -1 : 0} aria-label={`${label} · ${format("L_AI_USAGE_TITLE")}`}>
          {label}
        </button>
        <div id="chips" className={styles.chips}>
          {chips.map((c, i) => (
            <button {...trigger} key={c.provider} data-fit={c.provider} style={i < kept ? undefined : FOLDED} aria-label={c.name}>
              <ProviderLogo provider={c.provider} />
              {c.text}
              {c.state === "stale" && <Icon name="warning" />}
            </button>
          ))}
        </div>
        <button {...trigger} id="moreChips" data-fit="more" style={folded.length > 0 ? undefined : FOLDED} aria-label={`${more} · ${folded.map((c) => c.name).join(", ")}`}>
          {more}
        </button>
        {chips.length > 0 && <RefreshButton className={styles.flat} data-fit="refresh" refreshing={data.refreshing} onRefresh={data.onRefresh} />}
        {/* 먼저 닫아 포커스를 연 칩으로 돌린다 — 설정 창이 닫힐 때 돌아올 곳. */}
        {open && (
          <UsagePopup
            {...data}
            providers={chips.map((c) => c.provider)}
            onOpenSettings={
              onOpenSettings &&
              (() => {
                close();
                onOpenSettings();
              })
            }
          />
        )}
      </div>
    </div>
  );
}

/** 상태줄 AI 사용량 묶음(F13). 값과 콜백만 받는다. 보일 연결도 링크도 없으면 묶음 전체를 숨긴다. */
export function UsageBar(props: UsageData) {
  const chips = usageChips(props.providers, props.rows, props.prefs, props.now);
  const label = groupLabel(chips.length, props.links.length, props.prefs);
  return label === null ? null : <UsageGroup {...props} chips={chips} label={label} />;
}
