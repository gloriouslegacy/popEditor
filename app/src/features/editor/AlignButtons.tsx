import type { Align } from "../../domain";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import styles from "./Editor.module.css";

const ALIGNS = [
  ["left", "L_ALIGN_LEFT"],
  ["center", "L_ALIGN_CENTER"],
  ["right", "L_ALIGN_RIGHT"],
] as const satisfies readonly (readonly [Align, string])[];

type Props = { value: Align; disabled: boolean; onAlign: (value: Align) => void };

/** 글자 정렬 단추 세 개(F24) — 눌린 단추 = 지금 값. */
export function AlignButtons({ value, disabled, onAlign }: Props) {
  return (
    <div role="group" aria-label={format("L_ALIGN")} className={styles.align}>
      {ALIGNS.map(([align, label]) => (
        <button
          key={align}
          type="button"
          className={`${styles.btn} ${styles.ghost} ${styles.icon}`}
          aria-label={format(label)}
          title={format(label)}
          aria-pressed={value === align}
          disabled={disabled}
          onClick={() => onAlign(align)}
        >
          <Icon name={`align-${align}`} />
        </button>
      ))}
    </div>
  );
}
