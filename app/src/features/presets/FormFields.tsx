import type { LogoAnchor, OutputFormat, Preset } from "../../domain";
import { format } from "../../ui/messages";
import { LOGO_ANCHORS, OUTPUT_FORMATS, SIZE_CHIPS, fieldLabel, orientKey, type Draft, type Errors, type TextField } from "./presetDraft";
import styles from "./PresetForm.module.css";

/** 칸 묶음이 함께 받는 편집 상태. setText 는 여러 칸을 한 번에 바꾼다(해상도 칩). */
export interface Section {
  draft: Draft;
  errors: Errors;
  setText: (t: Partial<Record<TextField, string>>) => void;
  patch: (p: Partial<Preset>) => void;
}

function FieldError({ field, s }: { field: string; s: Section }) {
  const text = s.errors[field];
  return text ? (
    <span className={styles.err} data-testid={`err-${field}`}>
      {text}
    </span>
  ) : null;
}

export function TextInput({ field, testId, s }: { field: TextField; testId: string; s: Section }) {
  return (
    <div className={styles.field}>
      <label className={styles.label}>
        {fieldLabel(field)}
        <input
          className={styles.input}
          data-testid={testId}
          value={s.draft.text[field]}
          aria-invalid={Boolean(s.errors[field])}
          onChange={(e) => s.setText({ [field]: e.target.value })}
        />
      </label>
      <FieldError field={field} s={s} />
    </div>
  );
}

/** #res: 해상도 칩·너비·높이·방향(표시만)·분할 열·행. */
export function ResolutionFields({ s }: { s: Section }) {
  const { w, h } = s.draft.text;
  const orient = orientKey(w, h);
  return (
    <section className={styles.section} data-testid="res">
      <h2 className={styles.heading}>{format("L_SECTION_RES")}</h2>
      <div className={styles.chips} data-testid="resChips">
        {SIZE_CHIPS.map(([cw, ch]) => {
          const on = w === String(cw) && h === String(ch);
          return (
            <button
              type="button"
              key={`${cw}x${ch}`}
              className={`${styles.chip} ${on ? styles.on : ""}`}
              aria-pressed={on}
              onClick={() => s.setText({ w: String(cw), h: String(ch) })}
            >
              {format("L_SIZE", { w: cw, h: ch })}
            </button>
          );
        })}
      </div>
      <div className={styles.row}>
        <TextInput field="w" testId="w" s={s} />
        <TextInput field="h" testId="h" s={s} />
        <div className={styles.field}>
          <span className={styles.label}>{format("L_ORIENT")}</span>
          <span data-testid="orient">{orient && format(orient)}</span>
        </div>
      </div>
      <div className={styles.row}>
        <TextInput field="grid.cols" testId="cols" s={s} />
        <TextInput field="grid.rows" testId="rows" s={s} />
      </div>
    </section>
  );
}

/** presets_validate 가 파일명 예시의 `{project}` 자리에 넣는 고정 토큰(Rust presets EXAMPLE_PROJECT). */
const EXAMPLE_PROJECT = "{p}";

/** #out: 출력 형식(1개 이상)·DPI·파일명 규칙·예시(#fprev, presets.validate 결과). */
export function OutputFields({ s, example }: { s: Section; example: string | null }) {
  const outputs = s.draft.preset.outputs;
  // 순서는 OUTPUT_FORMATS 순으로 고정.
  const toggle = (target: OutputFormat) =>
    s.patch({ outputs: OUTPUT_FORMATS.map(([f]) => f).filter((f) => (f === target ? !outputs.includes(f) : outputs.includes(f))) });
  return (
    <section className={styles.section} data-testid="out">
      <h2 className={styles.heading}>{format("L_SECTION_OUT")}</h2>
      <div className={styles.field}>
        <span className={styles.label}>{fieldLabel("outputs")}</span>
        <div className={styles.chips}>
          {OUTPUT_FORMATS.map(([f, key]) => (
            <label key={f} className={styles.chip}>
              <input type="checkbox" data-testid={`out-${f}`} checked={outputs.includes(f)} onChange={() => toggle(f)} />
              {format(key)}
            </label>
          ))}
        </div>
        <FieldError field="outputs" s={s} />
      </div>
      <TextInput field="dpi" testId="dpi" s={s} />
      <TextInput field="fileNamePattern" testId="fname" s={s} />
      <p className={styles.note} data-testid="fprev">
        {example !== null && format("L_FILE_NAME_EXAMPLE", { example: example.replaceAll(EXAMPLE_PROJECT, format("L_PRESET_EXAMPLE_PROJECT")) })}
      </p>
    </section>
  );
}

const MARGINS = ["safeMargin.top", "safeMargin.bottom", "safeMargin.left", "safeMargin.right"] as const;

/** #safe: 안전 여백 상·하·좌·우(#margin-*)·로고 고정 위치(#logoPos). */
export function SafeFields({ s }: { s: Section }) {
  return (
    <section className={styles.section} data-testid="safe">
      <h2 className={styles.heading}>{format("L_SECTION_SAFE")}</h2>
      <div className={styles.row} data-testid="margin">
        {MARGINS.map((f) => (
          <TextInput key={f} field={f} testId={f.replace("safeMargin.", "margin-")} s={s} />
        ))}
      </div>
      <div className={styles.field}>
        <label className={styles.label}>
          {fieldLabel("logoAnchor")}
          <select
            className={styles.input}
            data-testid="logoPos"
            value={s.draft.preset.logoAnchor}
            onChange={(e) => s.patch({ logoAnchor: e.target.value as LogoAnchor })}
          >
            {LOGO_ANCHORS.map(([a, key]) => (
              <option key={a} value={a}>
                {format(key)}
              </option>
            ))}
          </select>
        </label>
        <FieldError field="logoAnchor" s={s} />
      </div>
    </section>
  );
}
