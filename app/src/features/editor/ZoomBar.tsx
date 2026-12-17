import { Icon, type IconName } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { fromSlider, shown, slider, step, ZOOM_MAX, ZOOM_MIN } from "./zoomRules";
import styles from "./Zoom.module.css";

/** −/+ 한 번에 바뀌는 표시 값(%, F23). */
const STEP = 10;

type Props = {
  /** 지금 배율(1 = 100%). 맞춤 값이면 범위 밖일 수 있다. */
  scale: number;
  /** 손 배율(%)로 바꿈. */
  onPercent: (n: number) => void;
  onFit: () => void;
};

function StepButton({ icon, label, onClick }: { icon: IconName; label: string; onClick: () => void }) {
  return (
    <button type="button" className={styles.flat} aria-label={label} title={label} onClick={onClick}>
      <Icon name={icon} />
    </button>
  );
}

/** 편집기 상태줄 오른쪽 확대 묶음(F23): − · 슬라이더(1%) · + · n% · 맞춤. */
export function ZoomBar({ scale, onPercent, onFit }: Props) {
  const label = format("L_ZOOM");
  const text = `${shown(scale)}%`;
  return (
    <span role="group" aria-label={label} className={styles.zoom}>
      <StepButton icon="minus" label={format("L_ZOOM_OUT")} onClick={() => onPercent(step(scale, -STEP))} />
      <input
        type="range"
        className={styles.range}
        min={ZOOM_MIN}
        max={ZOOM_MAX}
        step={1}
        value={slider(scale)}
        aria-label={label}
        aria-valuetext={text}
        onChange={(e) => onPercent(fromSlider(e.currentTarget.valueAsNumber))}
      />
      <StepButton icon="plus" label={format("L_ZOOM_IN")} onClick={() => onPercent(step(scale, STEP))} />
      <output className={styles.value}>{text}</output>
      <button type="button" className={styles.flat} onClick={onFit}>
        {format("L_ZOOM_FIT")}
      </button>
    </span>
  );
}
