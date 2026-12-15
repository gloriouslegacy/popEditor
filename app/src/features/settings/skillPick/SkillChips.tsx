import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { useSkills } from "../skills/skillsStore";
import { shownTitle } from "../skills/skillRules";
import styles from "./Pick.module.css";

type Props = {
  /** 고른 순서의 스킬 이름. */
  names: readonly string[];
  /** `×` — 부른 쪽이 칩을 빼고 입력칸으로 포커스를 돌린다. */
  onRemove: (name: string) => void;
};

/** 입력칸 위 고른 스킬 칩 줄(F15). 목록에 없는 이름(그새 지워짐)은 이름 그대로 보인다. */
export function SkillChips({ names, onRemove }: Props) {
  const { rows } = useSkills();
  if (!names.length) return null;
  return (
    <ul className={styles.chips} aria-label={format("L_SKILL_CHIPS")}>
      {names.map((name) => {
        const row = rows?.find((r) => r.name === name);
        const title = row ? shownTitle(row) : name;
        return (
          <li key={name} className={styles.chip}>
            <Icon name="book" />
            <span>{title}</span>
            <button
              type="button"
              aria-label={format("L_SKILL_CHIP_REMOVE", { title })}
              title={format("L_SKILL_CHIP_REMOVE_TIP")}
              onClick={() => onRemove(name)}
            >
              <Icon name="close" />
            </button>
          </li>
        );
      })}
    </ul>
  );
}
