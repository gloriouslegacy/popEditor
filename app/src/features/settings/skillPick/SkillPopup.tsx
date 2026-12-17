import { useLayoutEffect, useRef } from "react";
import { format } from "../../../ui/messages";
import { shownDescription, shownTitle } from "../skills/skillRules";
import type { SkillTrigger } from "./useSkillTrigger";
import styles from "./Pick.module.css";

const optionId = (id: string, index: number): string => `${id}-${index}`;

/** 입력칸에 펼쳐 넣는 콤보박스 속성(F15) — 포커스는 입력칸에 둔 채 고르는 줄을 aria-activedescendant 로 알린다. */
export function skillComboProps(trigger: SkillTrigger, id: string) {
  const open = trigger.hits.length > 0;
  return {
    role: "combobox",
    "aria-autocomplete": "list",
    "aria-controls": open ? id : undefined,
    "aria-expanded": open,
    "aria-activedescendant": open ? optionId(id, trigger.active) : undefined,
  } as const;
}

type Props = {
  trigger: SkillTrigger;
  /** 목록 id — 입력칸의 `skillComboProps(trigger, id)` 와 같은 값. */
  id: string;
  /** 입력칸 위에 놓고 위로 연다(화면 아래쪽 입력칸). 기본은 입력칸 아래에 놓고 아래로. */
  up?: boolean;
};

/** `/`·`$` 스킬 고르기 팝업(F15). 후보가 없으면 그리지 않는다. 누르는 동안 입력칸 포커스를 지킨다. */
export function SkillPopup({ trigger, id, up = false }: Props) {
  const list = useRef<HTMLDivElement>(null);
  const { hits, active, pick } = trigger;
  useLayoutEffect(() => {
    const box = list.current;
    const row = box?.children[active] as HTMLElement | undefined;
    if (!box || !row) return;
    box.scrollTop = Math.min(row.offsetTop, Math.max(box.scrollTop, row.offsetTop + row.offsetHeight - box.clientHeight));
  }, [active, hits]);
  if (!hits.length) return null;
  return (
    <div className={styles.anchor}>
      <div
        ref={list}
        id={id}
        role="listbox"
        aria-label={format("L_SETTINGS_SKILLS")}
        className={`${styles.pop} ${up ? styles.up : styles.down}`}
        onMouseDown={(e) => e.preventDefault()}
      >
        {hits.map((s, i) => {
          const description = shownDescription(s);
          return (
            <div
              key={s.name}
              id={optionId(id, i)}
              role="option"
              aria-selected={i === active}
              className={styles.option}
              onClick={() => pick(i)}
            >
              <b>{shownTitle(s)}</b>
              {description && <small title={description}>{description}</small>}
            </div>
          );
        })}
      </div>
    </div>
  );
}
