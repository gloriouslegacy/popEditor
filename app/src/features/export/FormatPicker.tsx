import { useId } from "react";
import type { OutputFormat } from "../../domain";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { FORMATS, isVector, toggleFormat } from "./exportRules";
import styles from "./Export.module.css";
import panel from "./ExportPanel.module.css";

type Props = {
  value: OutputFormat[];
  /** exportRules.pdfMinDpi 결과. null 이 아니면 PDF·.ai 를 끄고 사유를 보인다. */
  minDpi: number | null;
  onChange: (formats: OutputFormat[]) => void;
};

/** 형식 4개 다중 선택(F9). 페이지가 너무 크면 PDF·.ai 만 끄고(고른 값은 그대로) 사유 한 줄. */
export function FormatPicker({ value, minDpi, onChange }: Props) {
  const id = useId();
  const whyId = `${id}-why`;
  return (
    <section className={panel.section} role="group" aria-labelledby={id} data-testid="formats">
      <h2 id={id} className={panel.heading}>
        {format("L_PRESET_GROUP_FORMAT")}
      </h2>
      <div>
        {FORMATS.map(([f, label, desc]) => {
          const off = minDpi !== null && isVector(f);
          const descId = `${id}-${f}`;
          return (
            <div key={f} className={panel.fmt}>
              <label>
                <input
                  type="checkbox"
                  data-testid={`fmt-${f}`}
                  checked={value.includes(f) && !off}
                  disabled={off}
                  aria-describedby={off ? `${descId} ${whyId}` : descId}
                  onChange={() => onChange(toggleFormat(value, f))}
                />
                <b>{format(label)}</b>
              </label>
              <span id={descId}>{format(desc)}</span>
            </div>
          );
        })}
      </div>
      {minDpi !== null && (
        <p id={whyId} className={styles.warn} data-testid="fmtBlocked">
          <Icon name="warning" />
          {format("W_PDF_PAGE_TOO_LARGE", { dpi: minDpi })}
        </p>
      )}
      {value.length === 0 && (
        <p className={styles.err} role="alert" data-testid="fmtNone">
          {format("I_EXPORT_FORMAT_NONE")}
        </p>
      )}
    </section>
  );
}
