import type { skills } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { useMenuButton } from "../../../ui/useMenuButton";
import sections from "../Sections.module.css";
import list from "./SkillList.module.css";
import { shownDescription, shownTitle } from "./skillRules";
import styles from "./Skills.module.css";

/** 메뉴 항목: 글자 키·동작·위험 표시. */
export type MenuItem = [key: string, run: () => void, danger?: boolean];

type Props = { row: skills.SkillRow; busy: boolean; items: MenuItem[]; onToggle: () => void };

/** 스킬 목록 한 줄(F15·F21): 제목·설명 한 줄 / 쓰는 때 / 켜기 스위치 / 더 보기 메뉴. 출처는 묶음 제목이 보인다. */
export function SkillRow({ row, busy, items, onToggle }: Props) {
  const title = shownTitle(row);
  const description = shownDescription(row);
  const auto = row.when === "auto";
  return (
    <li className={list.row} data-testid={`skill_${row.name}`}>
      <div className={list.info}>
        <b>{title}</b>
        {description && <small>{description}</small>}
      </div>
      <span className={list.when}>
        {auto && <Icon name="sync" />}
        {format(auto ? "L_SKILL_WHEN_AUTO" : "L_SKILL_WHEN_MANUAL")}
      </span>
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

/** 더 보기 메뉴(동작은 `useMenuButton`). */
function RowMenu({ label, items, busy }: { label: string; items: MenuItem[]; busy: boolean }) {
  const m = useMenuButton(busy);
  return (
    <div {...m.wrapProps}>
      <button {...m.buttonProps} className={`${styles.btn} ${styles.icon} ${list.ghost}`} title={format("L_SKILL_MORE")} aria-label={label}>
        <Icon name="dots" />
      </button>
      {m.open && (
        <ul {...m.menuProps} aria-label={label}>
          {items.map(([key, run, danger]) => (
            <li key={key} role="none">
              <button type="button" role="menuitem" className={danger ? styles.danger : undefined} onClick={m.pick(run)}>
                {format(key)}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
