import { useId, useState, type ReactNode } from "react";
import type { Layouts } from "../../canvas";
import type { Element, FontRef } from "../../domain";
import type { fonts } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { checkField, type FieldError, type FieldValue, type InputField } from "./fieldRules";
import css from "./Panels.module.css";

const LABEL: Record<InputField, string> = {
  x: "L_FIELD_X",
  y: "L_FIELD_Y",
  w: "L_FIELD_W",
  h: "L_FIELD_H",
  size: "L_FIELD_SIZE",
  text: "L_FIELD_TEXT",
  color: "L_FIELD_COLOR",
  aiNote: "L_FIELD_AI_NOTE",
};

/** 칸에 보일 지금 값(문자열). 그 종류에 없는 칸은 부르지 않는다. */
function valueOf(el: Element, field: InputField): string {
  switch (field) {
    case "text":
    case "size":
      return el.kind === "text" ? String(el[field]) : "";
    case "color":
      return (el.kind === "text" ? el.color : el.kind === "shape" ? el.fill : null) ?? "";
    case "aiNote":
      return (el.kind === "image" ? el.aiNote : undefined) ?? "";
    default:
      return String(el[field]);
  }
}

/** 칸 검사 결과를 돌려준다(true = 통과). 실패면 칸이 지금 값으로 돌아간다. */
type Commit = (field: InputField, raw: string) => boolean;

interface FieldProps {
  el: Element;
  field: InputField;
  errId: string;
  invalid: boolean;
  commit: Commit;
  multiline?: boolean;
  wide?: boolean;
  children?: ReactNode;
}

/** 라벨 + 입력칸. 칸을 떠날 때(입력칸은 Enter 도) 검사, 요소 값이 바뀌면 입력 중 글자를 새 값으로 맞춘다. */
function Field({ el, field, errId, invalid, commit, multiline, wide, children }: FieldProps) {
  const id = useId();
  const value = valueOf(el, field);
  const [draft, setDraft] = useState(value);
  const [prev, setPrev] = useState(value);
  if (prev !== value) {
    setPrev(value);
    setDraft(value);
  }
  const done = () => {
    if (!commit(field, draft)) setDraft(value);
  };
  const common = {
    id,
    className: css.input,
    value: draft,
    "aria-invalid": invalid,
    "aria-describedby": invalid ? errId : undefined,
    onBlur: done,
  };
  const input = multiline ? (
    <textarea {...common} onChange={(e) => setDraft(e.target.value)} />
  ) : (
    <input
      {...common}
      inputMode={field === "color" ? undefined : "numeric"}
      onChange={(e) => setDraft(e.target.value)}
      onKeyDown={(e) => e.key === "Enter" && done()}
    />
  );
  return (
    <div className={wide ? css.wide : undefined}>
      <label className={css.label} htmlFor={id}>
        {format(LABEL[field])}
      </label>
      {children ? (
        <div className={css.pick}>
          {children}
          {input}
        </div>
      ) : (
        input
      )}
    </div>
  );
}

interface FontProps {
  value: FontRef;
  /** null = 목록을 읽는 중(없는 폰트 표시를 아직 하지 않음). */
  families: fonts.FontFamily[] | null;
  onChange: (f: FontRef) => void;
  children: ReactNode;
}

/** 패밀리(한 줄 전체) + 굵기(글자 크기 옆). 굵기 목록 = 폰트 목록(F11)의 그 패밀리 굵기, 목록에 없는 저장값은 "(없음)". */
function FontFields({ value, families, onChange, children }: FontProps) {
  const famId = useId();
  const weightId = useId();
  const fam = families?.find((f) => f.family === value.family);
  const known = (ok: boolean, name: string | number) => (ok || families === null ? String(name) : format("L_FONT_MISSING", { name }));
  const weights = fam?.weights.includes(value.weight) ? fam.weights : [value.weight, ...(fam?.weights ?? [])];
  const pick = (family: string) => {
    const ws = families?.find((f) => f.family === family)?.weights ?? [];
    onChange({ family, weight: ws.includes(value.weight) ? value.weight : ws[0] });
  };
  return (
    <>
      <div className={css.wide}>
        <label className={css.label} htmlFor={famId}>
          {format("L_FIELD_FONT")}
        </label>
        <select id={famId} className={css.input} value={value.family} onChange={(e) => pick(e.target.value)}>
          {!fam && <option value={value.family}>{known(false, value.family)}</option>}
          {families?.map((f) => (
            <option key={f.family} value={f.family}>
              {f.source === "upload" ? format("L_FONT_UPLOADED", { name: f.family }) : f.family}
            </option>
          ))}
        </select>
      </div>
      <div>
        <label className={css.label} htmlFor={weightId}>
          {format("L_WEIGHT")}
        </label>
        <select
          id={weightId}
          className={css.input}
          value={value.weight}
          onChange={(e) => onChange({ ...value, weight: Number(e.target.value) })}
        >
          {weights.map((w) => (
            <option key={w} value={w}>
              {known(Boolean(fam?.weights.includes(w)), w)}
            </option>
          ))}
        </select>
      </div>
      {children}
    </>
  );
}

interface Props {
  /** 선택한 요소(없으면 안내 문구). */
  element: Element | null;
  /** 폰트 목록(fonts.list), null = 읽는 중. */
  families: fonts.FontFamily[] | null;
  /** 레이아웃 결과(useLayouts) — 대체 폰트 표식에 쓴다. */
  layouts: Layouts;
  /** 검사를 통과한 값만(editorReducer setProp 에 그대로). */
  onChange: (value: FieldValue) => void;
}

type FieldsProps = Omit<Props, "element"> & { el: Element };

/** 선택한 요소의 칸들. 오류는 그 칸 묶음 바로 아래에, 칸 라벨을 넣어 보인다. */
function Fields({ el, families, layouts, onChange }: FieldsProps) {
  const base = useId();
  const [errors, setErrors] = useState<Partial<Record<InputField, FieldError>>>({});
  const commit: Commit = (field, raw) => {
    const r = checkField(el, field, raw);
    setErrors((e) => ({ ...e, [field]: r.ok ? undefined : r.error }));
    if (r.ok && raw !== valueOf(el, field)) onChange(r.value);
    return r.ok;
  };
  const errId = (f: InputField) => `${base}-${f}`;
  const field = (f: InputField, extra: Partial<FieldProps> = {}) => (
    <Field el={el} field={f} errId={errId(f)} invalid={Boolean(errors[f])} commit={commit} {...extra} />
  );
  const errs = (...fs: InputField[]) =>
    fs.map((f) => {
      const e = errors[f];
      return (
        e && (
          <p key={f} id={errId(f)} className={`${css.err} ${css.wide}`} role="alert">
            {formatError({ code: e.code, params: { ...e.params, field: format(LABEL[f]) } })}
          </p>
        )
      );
    });
  const color = el.kind === "text" ? el.color : el.kind === "shape" ? (el.fill ?? "#000000") : null;
  return (
    <div className={css.props}>
      {el.kind === "text" && (
        <>
          {field("text", { multiline: true, wide: true })}
          {errs("text")}
        </>
      )}
      {field("x")}
      {field("y")}
      {errs("x", "y")}
      {field("w")}
      {field("h")}
      {errs("w", "h")}
      {color !== null && (
        <>
          {field("color", {
          wide: true,
          children: (
            <input
              type="color"
              className={css.swatch}
              aria-label={format("L_FIELD_COLOR_PICK")}
              value={color.toLowerCase()}
              onChange={(e) => commit("color", e.target.value)}
            />
          ),
          })}
          {errs("color")}
        </>
      )}
      {el.kind === "text" && (
        <FontFields value={el.font} families={families} onChange={(value) => onChange({ field: "font", value })}>
          {field("size")}
          {errs("size")}
          {layouts[el.id]?.fallback && (
            <p className={`${css.note} ${css.wide}`}>
              <Icon name="warning" />
              {format("L_WARN_FALLBACK")}
            </p>
          )}
        </FontFields>
      )}
      {el.kind === "image" && (
        <>
          {field("aiNote", { multiline: true, wide: true })}
          {errs("aiNote")}
        </>
      )}
    </div>
  );
}

/** 속성 패널(F8, #props). 요소가 바뀌면 칸·오류를 새로 만든다. */
export function PropsPanel({ element, ...rest }: Props) {
  return (
    <section className={css.pane}>
      <h2 className={css.title}>{format("L_PROPS")}</h2>
      {element ? <Fields key={element.id} el={element} {...rest} /> : <p className={css.empty}>{format("I_PROPS_EMPTY")}</p>}
    </section>
  );
}
