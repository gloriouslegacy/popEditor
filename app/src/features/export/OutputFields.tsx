import { useId } from "react";
import { format, formatError } from "../../ui/messages";
import { fieldError, type NumField } from "./exportRules";
import styles from "./Export.module.css";
import panel from "./ExportPanel.module.css";

type FieldProps = {
  field: NumField;
  label: string;
  value: string;
  disabled: boolean;
  hint: string | null;
  onChange: (field: NumField, text: string) => void;
};

function NumInput({ field, label, value, disabled, hint, onChange }: FieldProps) {
  const id = useId();
  const error = disabled ? null : fieldError(field, value);
  return (
    <div className={panel.field}>
      <label htmlFor={id}>{format(label)}</label>
      <input
        id={id}
        className={panel.input}
        data-testid={field}
        inputMode="numeric"
        value={value}
        disabled={disabled}
        aria-invalid={Boolean(error)}
        aria-describedby={`${id}-msg`}
        onChange={(e) => onChange(field, e.target.value)}
      />
      <span id={`${id}-msg`} className={error ? styles.err : styles.hint} data-testid={`${field}-msg`}>
        {error ? formatError(error) : hint}
      </span>
    </div>
  );
}

type Props = {
  dpi: string;
  jpgQuality: string;
  /** JPG 를 골랐을 때만 품질 칸을 켠다. */
  jpgOn: boolean;
  /** PDF 페이지 mm. PDF·.ai 를 고르지 않았거나 DPI 가 범위 밖이면 null(줄 없음). */
  pdfMm: { w: number; h: number } | null;
  onChange: (field: NumField, text: string) => void;
};

/** `품질` 묶음: DPI·JPG 품질 칸(F9, 이번 출력만)과 PDF 페이지 크기 줄. 입력마다 범위를 검사해 칸 아래에 E_RANGE, 넣은 값은 그대로 둔다. */
export function OutputFields({ dpi, jpgQuality, jpgOn, pdfMm, onChange }: Props) {
  const id = useId();
  return (
    <section className={panel.section} aria-labelledby={id} data-testid="quality">
      <h2 id={id} className={panel.heading}>
        {format("L_EXPORT_GROUP_QUALITY")}
      </h2>
      <div className={panel.two} data-testid="outputFields">
        <NumInput field="dpi" label="L_FIELD_DPI" value={dpi} disabled={false} hint={format("I_EXPORT_DPI_ONCE")} onChange={onChange} />
        <NumInput
          field="jpgQuality"
          label="L_FIELD_JPG_QUALITY"
          value={jpgQuality}
          disabled={!jpgOn}
          hint={jpgOn ? null : format("I_EXPORT_JPG_ONLY")}
          onChange={onChange}
        />
      </div>
      {pdfMm && (
        <p className={panel.kv} data-testid="pdfSize">
          <span>{format("L_EXPORT_PDF_PAGE", pdfMm)}</span>
        </p>
      )}
    </section>
  );
}
