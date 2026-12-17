import { useEffect, useId, useRef, type KeyboardEvent } from "react";
import type { settings } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { fullName } from "../connText";
import { menuRows, type MenuRow } from "./connChoice";
import styles from "./AiPick.module.css";

type Props = {
  ov: settings.AiOverview;
  /** 고른 연결(✓). null = 아직 없음. */
  value: settings.ConnId | null;
  /** 쓸 수 있는 연결을 누름(onClose 뒤). 못 쓰는 줄은 부르지 않는다. */
  onPick: (id: settings.ConnId) => void;
  /** `모델 관리…`(onClose 뒤) — 부른 쪽이 설정 창 AI 절을 연다. */
  onManage: () => void;
  /** Esc·고름·모델 관리 — 부른 쪽이 메뉴를 닫고 단추로 포커스를 돌린다. */
  onClose: () => void;
  id?: string;
};

type GroupProps = { group: MenuRow["group"]; rows: MenuRow[]; value: settings.ConnId | null; onRow: (r: MenuRow) => void };

function Group({ group, rows, value, onRow }: GroupProps) {
  const head = useId();
  return (
    <div role="group" aria-labelledby={head}>
      <div id={head} role="presentation" className={styles.head}>
        {format(`L_CONN_TAG_${group.toUpperCase()}`)}
      </div>
      {rows.map((r) => (
        <button
          key={r.id}
          type="button"
          role="menuitemradio"
          aria-checked={r.id === value}
          aria-disabled={!r.usable || undefined}
          className={styles.opt}
          onClick={() => onRow(r)}
        >
          <span className={styles.name}>{fullName(r.id)}</span>
          {r.stateKey && <span className={styles.state}>{format(r.stateKey)}</span>}
          <span className={styles.check}>
            <Icon name="check" />
          </span>
        </button>
      ))}
    </div>
  );
}

/** 연결 메뉴(F21 T21.9·F22 T22.2): 묶음별 7종(못 쓰는 연결은 회색·상태 글자) → `모델 관리…`. ↑↓ 로 줄 이동, Esc 닫기. */
export function ConnMenu({ ov, value, onPick, onManage, onClose, id }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const box = ref.current;
    (box?.querySelector<HTMLElement>("[aria-checked=true]") ?? box?.querySelector<HTMLElement>("[role^=menuitem]"))?.focus();
  }, []);
  const rows = menuRows(ov);
  const choose = (run: () => void) => {
    onClose();
    run();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      onClose();
      return;
    }
    const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!d || !ref.current) return;
    e.preventDefault();
    const items = [...ref.current.querySelectorAll<HTMLElement>("[role^=menuitem]")];
    const at = items.indexOf(document.activeElement as HTMLElement);
    items[(at + d + items.length) % items.length].focus();
  };

  return (
    <div ref={ref} id={id} role="menu" aria-label={format("L_AIP_CONN")} className={styles.menu} onKeyDown={onKeyDown}>
      {[...new Set(rows.map((r) => r.group))].map((g) => (
        <Group key={g} group={g} rows={rows.filter((r) => r.group === g)} value={value} onRow={(r) => r.usable && choose(() => onPick(r.id))} />
      ))}
      <hr className={styles.rule} />
      <button type="button" role="menuitem" className={styles.opt} onClick={() => choose(onManage)}>
        <span className={styles.name}>{format("L_CONN_MANAGE")}</span>
      </button>
    </div>
  );
}
