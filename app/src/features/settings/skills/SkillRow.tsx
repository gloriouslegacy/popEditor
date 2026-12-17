import type { skills } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { useMenuButton } from "../../../ui/useMenuButton";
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

/** 더 보기 메뉴(동작은 `useMenuButton`). */
function RowMenu({ label, items, busy }: { label: string; items: MenuItem[]; busy: boolean }) {
  const m = useMenuButton(busy);
  return (
    <div {...m.wrapProps}>
      <button {...m.buttonProps} className={`${styles.btn} ${styles.icon}`} title={format("L_SKILL_MORE")} aria-label={label}>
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
