import { useId, type ReactNode } from "react";
import type { LogoAnchor, OutputFormat, Preset } from "../../domain";
import { format } from "../../ui/messages";
import { LOGO_ANCHORS, OUTPUT_FORMATS, SIZE_CHIPS, fieldLabel, orientKey, type Draft, type Errors, type TextField } from "./presetDraft";
import styles from "./PresetForm.module.css";
import box from "./Group.module.css";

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

function Input({ field, testId, s, id }: { field: TextField; testId: string; s: Section; id?: string }) {
  return (
    <input
      id={id}
      className={styles.input}
      data-testid={testId}
      value={s.draft.text[field]}
      aria-invalid={Boolean(s.errors[field])}
      onChange={(e) => s.setText({ [field]: e.target.value })}
    />
  );
}

export function TextInput({ field, testId, s }: { field: TextField; testId: string; s: Section }) {
  return (
    <div className={styles.field}>
      <label className={styles.label}>
        {fieldLabel(field)}
        <Input field={field} testId={testId} s={s} />
      </label>
      <FieldError field={field} s={s} />
    </div>
  );
}

/** 묶음: 제목 + 테두리 상자(ui.md v0.2.0 프리셋). */
export function Group({ title, testId, children }: { title: string; testId?: string; children: ReactNode }) {
  return (
    <div className={box.group} data-testid={testId}>
      <h3 className={box.title}>{title}</h3>
      <div className={box.box}>{children}</div>
    </div>
  );
}

/** 상자 안 한 줄: 왼쪽 이름(id 가 있으면 그 칸의 label)·오른쪽 값. 이름이 없으면 값이 줄 전체를 쓴다. */
export function Row({ name, id, children }: { name?: string; id?: string; children: ReactNode }) {
  return (
    <div className={box.row}>
      {name &&
        (id ? (
          <label className={box.name} htmlFor={id}>
            {name}
          </label>
        ) : (
          <span className={box.name}>{name}</span>
        ))}
      <div className={name ? box.ctl : box.wide}>{children}</div>
    </div>
  );
}

function RowInput({ field, testId, s, children }: { field: TextField; testId: string; s: Section; children?: ReactNode }) {
  const id = useId();
  return (
    <Row name={fieldLabel(field)} id={id}>
      <Input field={field} testId={testId} s={s} id={id} />
      <FieldError field={field} s={s} />
      {children}
    </Row>
  );
}

/** #res: 해상도 칩·너비·높이·방향(표시만)·분할 열·행. */
export function ResolutionFields({ s }: { s: Section }) {
  const { w, h } = s.draft.text;
  const orient = orientKey(w, h);
  return (
    <section className={styles.section} data-testid="res">
      <h2 className={styles.heading}>{format("L_SECTION_RES")}</h2>
      <Group title={format("L_PRESET_GROUP_SIZE")}>
        <Row>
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
        </Row>
        <RowInput field="w" testId="w" s={s} />
        <RowInput field="h" testId="h" s={s} />
        <Row name={format("L_ORIENT")}>
          <span className={box.val} data-testid="orient">
            {orient && format(orient)}
          </span>
        </Row>
      </Group>
      <Group title={format("L_PRESET_GROUP_SPLIT")}>
        <RowInput field="grid.cols" testId="cols" s={s} />
        <RowInput field="grid.rows" testId="rows" s={s} />
      </Group>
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
      <Group title={format("L_PRESET_GROUP_FORMAT")}>
        <Row name={fieldLabel("outputs")}>
          <div className={styles.chips}>
            {OUTPUT_FORMATS.map(([f, key]) => (
              <label key={f} className={styles.chip}>
                <input type="checkbox" data-testid={`out-${f}`} checked={outputs.includes(f)} onChange={() => toggle(f)} />
                {format(key)}
              </label>
            ))}
          </div>
          <FieldError field="outputs" s={s} />
        </Row>
        <RowInput field="dpi" testId="dpi" s={s} />
      </Group>
      <Group title={format("L_PRESET_GROUP_FILENAME")}>
        <RowInput field="fileNamePattern" testId="fname" s={s}>
          <p className={styles.note} data-testid="fprev">
            {example !== null &&
              format("L_FILE_NAME_EXAMPLE", { example: example.replaceAll(EXAMPLE_PROJECT, format("L_PRESET_EXAMPLE_PROJECT")) })}
          </p>
        </RowInput>
      </Group>
    </section>
  );
}

const MARGINS = ["safeMargin.top", "safeMargin.bottom", "safeMargin.left", "safeMargin.right"] as const;

/** #safe: 안전 여백 상·하·좌·우(#margin-*)·로고 고정 위치(#logoPos). */
export function SafeFields({ s }: { s: Section }) {
  const id = useId();
  return (
    <section className={styles.section} data-testid="safe">
      <h2 className={styles.heading}>{format("L_SECTION_SAFE")}</h2>
      <Group title={format("L_PRESET_GROUP_MARGIN")} testId="margin">
        {MARGINS.map((f) => (
          <RowInput key={f} field={f} testId={f.replace("safeMargin.", "margin-")} s={s} />
        ))}
      </Group>
      <Group title={format("L_PRESET_GROUP_LAYOUT")}>
        <Row name={fieldLabel("logoAnchor")} id={id}>
          <select
            id={id}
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
          <FieldError field="logoAnchor" s={s} />
        </Row>
      </Group>
    </section>
  );
}
