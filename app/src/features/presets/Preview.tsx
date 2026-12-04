import { limits as L, type LogoAnchor, type SafeMargin } from "../../domain";
import { format } from "../../ui/messages";
import styles from "./Preview.module.css";

interface Props {
  w: number;
  h: number;
  cols: number;
  rows: number;
  safe: SafeMargin;
  anchor: LogoAnchor;
  /** 받기만 한다 — 외부 리소스 로딩을 피하려고 로고는 사각형으로만 그린다. */
  logoUrl?: string;
}

const inRange = (v: number, min: number, max: number) => Number.isInteger(v) && v >= min && v <= max;
const marginMax = (side: number) => Math.floor((side * L.safeMarginMaxPercentOfSide) / 100);
/** 분할선 위치: floor(변/개수)*i, 나머지 px 는 마지막 열·행에 붙는다(F3 경고와 같은 규칙). */
const cuts = (side: number, n: number) => Array.from({ length: n - 1 }, (_, i) => Math.floor(side / n) * (i + 1));

/** 값이 domain limits 범위 안인지(즉시 검사와 같은 규칙). 밖이면 그리지 않는다. */
function isValid({ w, h, cols, rows, safe }: Props): boolean {
  const sizes = inRange(w, L.presetSizeMinPx, L.presetSizeMaxPx) && inRange(h, L.presetSizeMinPx, L.presetSizeMaxPx);
  const grid = inRange(cols, L.gridMin, L.gridMax) && inRange(rows, L.gridMin, L.gridMax);
  const vert = inRange(safe.top, 0, marginMax(h)) && inRange(safe.bottom, 0, marginMax(h));
  return sizes && grid && vert && inRange(safe.left, 0, marginMax(w)) && inRange(safe.right, 0, marginMax(w));
}

/** 안전 영역 안쪽에 붙인 로고 표시 사각형(짧은 변의 1/4 폭, 안전 영역보다 크지 않게). none 이면 null. */
function logoRect(w: number, h: number, safe: SafeMargin, anchor: LogoAnchor) {
  if (anchor === "none") return null;
  const innerW = w - safe.left - safe.right;
  const innerH = h - safe.top - safe.bottom;
  const lw = Math.min(Math.round(Math.min(w, h) / 4), innerW);
  const lh = Math.min(Math.round(lw * 0.35), innerH);
  const x = anchor[1] === "l" ? safe.left : anchor[1] === "r" ? w - safe.right - lw : safe.left + (innerW - lw) / 2;
  const y = anchor[0] === "t" ? safe.top : h - safe.bottom - lh;
  return { x, y, width: lw, height: lh };
}

/** 프리셋 미리보기(F3): 비율·비디오월 분할선·안전 여백 점선·로고 위치. viewBox 는 실제 px. */
export function Preview(props: Props) {
  if (!isValid(props)) return <div className={styles.box} data-testid="preview" />;
  const { w, h, cols, rows, safe, anchor } = props;
  const logo = logoRect(w, h, safe, anchor);
  return (
    <div className={styles.box}>
      <svg
        className={styles.svg}
        data-testid="preview"
        viewBox={`0 0 ${w} ${h}`}
        role="img"
        aria-label={format("L_PREVIEW", { w, h, cols, rows })}
      >
        <rect className={styles.bg} width={w} height={h} />
        {cuts(w, cols).map((x) => (
          <line key={`v${x}`} className={styles.cut} data-testid="vline" x1={x} y1={0} x2={x} y2={h} vectorEffect="non-scaling-stroke" />
        ))}
        {cuts(h, rows).map((y) => (
          <line key={`h${y}`} className={styles.cut} data-testid="hline" x1={0} y1={y} x2={w} y2={y} vectorEffect="non-scaling-stroke" />
        ))}
        <rect
          className={styles.safe}
          data-testid="safeBox"
          x={safe.left}
          y={safe.top}
          width={w - safe.left - safe.right}
          height={h - safe.top - safe.bottom}
          vectorEffect="non-scaling-stroke"
        />
        {logo && <rect className={styles.logo} data-testid="logoMark" {...logo} />}
      </svg>
    </div>
  );
}
