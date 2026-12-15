import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import type { skills } from "../../../ipc";
import { format } from "../../../ui/messages";
import sections from "../Sections.module.css";
import { shownDescription, shownTitle } from "./skillRules";
import styles from "./Skills.module.css";

/** 메뉴 항목: 글자 키·동작·위험 표시. */
export type MenuItem = [key: string, run: () => void, danger?: boolean];

type Props = { row: skills.SkillRow; busy: boolean; items: MenuItem[]; onToggle: () => void };

const WHERE: Record<skills.SkillWhere, string> = { generate: "L_SKILL_WHERE_GENERATE", edit: "L_SKILL_WHERE_EDIT" };

/** 스킬 목록 한 줄(F15): 제목·이름·출처 표지·설명 한 줄·쓰는 곳 / 쓰는 때 / 켜기 스위치 / 더 보기 메뉴. */
export function SkillRow({ row, busy, items, onToggle }: Props) {
  const title = shownTitle(row);
  const description = shownDescription(row);
  const where = row.where.map((w) => format(WHERE[w])).join(", ");
  return (
    <li className={styles.row} data-testid={`skill_${row.name}`}>
      <div className={styles.info}>
        <div className={styles.nm}>
          <b>{title}</b>
          <small>{row.name}</small>
          <span className={row.builtin ? styles.tag : `${styles.tag} ${styles.mine}`}>
            {format(row.builtin ? "L_SKILL_TAG_BUILTIN" : "L_SKILL_TAG_MINE")}
          </span>
        </div>
        {description && <div className={styles.desc}>{description}</div>}
        <small>{format("L_SKILL_WHERE_LIST", { list: where })}</small>
      </div>
      <span className={styles.when}>{format(row.when === "auto" ? "L_SKILL_WHEN_AUTO" : "L_SKILL_WHEN_MANUAL")}</span>
      {/* 바꾸는 중에도 포커스를 잃지 않게 disabled 대신 aria-disabled(일반 절 Switch 와 같음). */}
      <button
        type="button"
        role="switch"
        className={sections.sw}
        aria-checked={row.enabled}
        aria-label={format("L_SKILL_ENABLE", { title })}
        aria-disabled={busy}
        onClick={() => !busy && onToggle()}
      />
      <RowMenu label={format("L_SKILL_MORE_ITEM", { title })} items={items} busy={busy} />
    </li>
  );
}

/** shortcut: ui/Icon 에 점 세 개 모양이 없어 여기서 같은 규격(16px·currentColor)으로 그림, Icon 에 더하면 그것으로 바꿈. */
const Dots = () => (
  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" aria-hidden="true">
    <path d="M3.5 8h.01M8 8h.01M12.5 8h.01" />
  </svg>
);

/** 더 보기 메뉴: 열면 첫 항목으로, ↑↓ 로 돌고, Esc·고르기는 닫고 단추로, Tab·바깥 누르기는 닫기만. */
function RowMenu({ label, items, busy }: { label: string; items: MenuItem[]; busy: boolean }) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const entries = () => [...(wrap.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];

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

  return (
    <div ref={wrap} className={styles.more} onKeyDown={open ? onKey : undefined}>
      <button
        ref={trigger}
        type="button"
        className={`${styles.btn} ${styles.icon}`}
        title={format("L_SKILL_MORE")}
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        aria-disabled={busy}
        onClick={() => !busy && setOpen(!open)}
      >
        <Dots />
      </button>
      {open && (
        <ul id={menuId} role="menu" aria-label={label} className={styles.menu}>
          {items.map(([key, run, danger]) => (
            <li key={key} role="none">
              <button
                type="button"
                role="menuitem"
                className={danger ? styles.danger : undefined}
                onClick={() => {
                  close();
                  run();
                }}
              >
                {format(key)}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
