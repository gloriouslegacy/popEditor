import { useId } from "react";
import { createPortal } from "react-dom";
import { assetUrl } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { PRINT_MM_SCALE, type Print, type PrintMode } from "./usePrint";
import styles from "./Export.module.css";
import panel from "./ExportPanel.module.css";
import "./print.css";

const MODES: [PrintMode, string][] = [
  ["fit", "L_EXPORT_PRINT_FIT"],
  ["actual", "L_EXPORT_PRINT_ACTUAL"],
];

/** 인쇄 때만 보이는 그림(print.css). body 바로 아래에 두어 @media print 가 나머지를 통째로 숨긴다. */
function PrintArea({ p }: { p: Print }) {
  if (!p.job) return null;
  const width = p.mode === "actual" ? `${p.job.widthMm * PRINT_MM_SCALE}mm` : undefined;
  return createPortal(
    <div className="print-area" data-mode={p.mode} data-testid="printArea">
      <img
        key={p.job.n}
        src={assetUrl("tmp", p.job.key)}
        alt=""
        style={width ? { width } : undefined}
        onLoad={p.loaded}
        onError={p.broken}
        data-testid="printImg"
      />
    </div>,
    document.body,
  );
}

/**
 * `인쇄` 묶음(F9): 인쇄 크기(기본 용지에 맞춤, 실제 크기면 잘림 안내 한 줄)·실제 크기 mm(프리셋 DPI — 인쇄 그림과 같은 기준)와
 * 인쇄 버튼(보조 모양 — 주 버튼은 내보내기, 인쇄 중엔 끔).
 */
export function PrintPanel({ p, realMm }: { p: Print; realMm: { w: number; h: number } }) {
  const id = useId();
  const sizeId = `${id}-size`;
  return (
    <section className={panel.section} aria-labelledby={id} data-testid="printGroup">
      <h2 id={id} className={panel.heading}>
        {format("L_EXPORT_PRINT")}
      </h2>
      <div className={panel.field}>
        <span id={sizeId}>{format("L_EXPORT_PRINT_SIZE")}</span>
        <div className={panel.seg} role="radiogroup" aria-labelledby={sizeId} data-testid="printSize">
          {MODES.map(([m, label]) => (
            <label key={m}>
              <input type="radio" name={id} checked={p.mode === m} onChange={() => p.setMode(m)} data-testid={`print-${m}`} />
              {format(label)}
            </label>
          ))}
        </div>
      </div>
      <p className={panel.kv} data-testid="realSize">
        <span>{format("L_EXPORT_REAL_SIZE", realMm)}</span>
      </p>
      {p.mode === "actual" && (
        <p className={styles.warn} data-testid="printClipped">
          <Icon name="info" />
          {format("I_EXPORT_PRINT_CLIPPED")}
        </p>
      )}
      <button type="button" className={`${styles.btn} ${panel.start}`} disabled={p.busy} onClick={p.start} data-testid="print">
        {format("L_EXPORT_PRINT")}
      </button>
      <PrintArea p={p} />
    </section>
  );
}
