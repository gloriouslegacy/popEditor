import { useId, useState, type ReactNode } from "react";
import type { Layouts } from "../../canvas";
import type { Element, FontRef } from "../../domain";
import type { AppError, fonts } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { ensureCopied, FontPicker, type FontPick } from "../fontPick";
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
  /** 라벨이 묶음 제목(h3)이 되고 칸은 그 아래 한 줄 전체. 아니면 라벨이 칸 왼쪽. */
  heading?: boolean;
  disabled?: boolean;
  children?: ReactNode;
}

/** 라벨 + 입력칸. 칸을 떠날 때(입력칸은 Enter 도) 검사, 요소 값이 바뀌면 입력 중 글자를 새 값으로 맞춘다. */
function Field({ el, field, errId, invalid, commit, multiline, heading, disabled, children }: FieldProps) {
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
    disabled,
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
  const label = (
    <label className={heading ? undefined : css.label} htmlFor={id}>
      {format(LABEL[field])}
    </label>
  );
  if (!heading) {
    return (
      <div className={css.f}>
        {label}
        {input}
      </div>
    );
  }
  return (
    <>
      <h3 className={css.grpTitle}>{label}</h3>
      {children ? (
        <div className={css.f}>
          {children}
          {input}
        </div>
      ) : (
        input
      )}
    </>
  );
}

/** 속성 묶음 하나: 제목(없으면 첫 칸 라벨이 제목) + 칸들, 묶음 사이 나눔 선(ui.md 편집기). */
function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <div className={css.grp}>
      {title && <h3 className={css.grpTitle}>{format(title)}</h3>}
      {children}
    </div>
  );
}

interface FontProps {
  value: FontRef;
  /** null = 목록을 읽는 중(없는 폰트 표시를 아직 하지 않음). */
  families: fonts.FontFamily[] | null;
  onChange: (f: FontRef) => void;
  /** 내 폰트가 바뀌면(업로드·삭제·PC 복사) 부른다 — 부른 쪽이 families 를 다시 읽고, 실패는 부른 쪽이 남긴다. */
  onFontsChanged: () => Promise<void>;
  lock: FontLock;
  children: ReactNode;
}

/** PC 폰트 복사 중인지 — 편집 화면에 한 벌(useState), 속성 패널·도구 줄이 같이 잠기도록 둘 다 이것을 받는다. */
export type FontLock = readonly [boolean, (copying: boolean) => void];

/**
 * 폰트 고름을 요소에 적용한다(속성 패널·도구 줄 공용). PC 폰트는 적용하는 이 순간 복사하고 복사한 값으로 적용한다(F20) —
 * 복사 중에는 `lock` 으로 두 곳의 폰트·굵기·크기 칸을 잠그고, 실패면 요소를 바꾸지 않고 `error` 문구를 남긴다.
 * 적용은 폰트 칸 하나(setProp)라 그 사이 바뀐 다른 값은 그대로다.
 */
export function useFontApply(onChange: (f: FontRef) => void, onFontsChanged: () => Promise<void>, [copying, setCopying]: FontLock) {
  const [error, setError] = useState<string | null>(null);
  const pick = (p: FontPick) => {
    setError(null);
    if (!p.pcId) return onChange(p);
    setCopying(true);
    ensureCopied(p)
      .then(
        // 목록을 다시 읽은 뒤에 적용해야 캔버스가 새 패밀리를 찾는다. 다시 읽기가 실패해도 복사는 됐으니 적용한다.
        (copied) => {
          const apply = () => onChange(copied);
          return onFontsChanged().then(apply, apply);
        },
        // 오류 file 은 목록 id(hex) — 화면에는 패밀리 이름을 보인다.
        (e: AppError) => setError(formatError({ code: e.code, params: { ...e.params, file: p.family } })),
      )
      .finally(() => setCopying(false));
  };
  return { copying, error, pick };
}

/** 패밀리(폰트 고르기, 한 줄 전체) + 굵기·글자 크기(children) 한 줄. 굵기 목록 = 폰트 목록(F11)의 그 패밀리 굵기, 목록에 없는 저장값은 "(없음)". */
function FontFields({ value, families, onChange, onFontsChanged, lock, children }: FontProps) {
  const weightId = useId();
  const { copying, error, pick } = useFontApply(onChange, onFontsChanged, lock);
  const fam = families?.find((f) => f.family === value.family);
  const known = (ok: boolean, name: string | number) => (ok || families === null ? String(name) : format("L_FONT_MISSING", { name }));
  const weights = fam?.weights.includes(value.weight) ? fam.weights : [value.weight, ...(fam?.weights ?? [])];
  return (
    <>
      <div className={css.f}>
        <span className={css.label}>{format("L_FIELD_FONT")}</span>
        <div className={css.grow}>
          <FontPicker label={format("L_FIELD_FONT")} value={value} families={families} onChange={pick} onFontsChanged={onFontsChanged} disabled={copying} />
        </div>
      </div>
      {error && (
        <p className={css.err} role="alert">
          {error}
        </p>
      )}
      <div className={`${css.pair} ${css.fontPair}`}>
        <div className={css.f}>
          <label className={css.label} htmlFor={weightId}>
            {format("L_WEIGHT")}
          </label>
          <select
            id={weightId}
            className={css.input}
            value={value.weight}
            disabled={copying}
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
      </div>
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
  /** 내 폰트가 바뀌면 부른다 — 부른 쪽이 families 를 다시 읽는다. PC 복사는 이 약속이 끝난 뒤 적용한다. */
  onFontsChanged: () => Promise<void>;
  /** PC 폰트 복사 잠금 — 도구 줄 빠른 서식과 같은 것. */
  lock: FontLock;
}

type FieldsProps = Omit<Props, "element"> & { el: Element };

/** 색 칸 옆 색 고르기. 고른 값도 칸과 같은 검사를 거친다. */
function Swatch({ color, commit }: { color: string; commit: Commit }) {
  return (
    <input
      type="color"
      className={css.swatch}
      aria-label={format("L_FIELD_COLOR_PICK")}
      value={color.toLowerCase()}
      onChange={(e) => commit("color", e.target.value)}
    />
  );
}

/** 선택한 요소의 칸들. 오류는 그 칸 묶음 바로 아래에, 칸 라벨을 넣어 보인다. */
function Fields({ el, families, layouts, onChange, onFontsChanged, lock }: FieldsProps) {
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
          <p key={f} id={errId(f)} className={css.err} role="alert">
            {formatError({ code: e.code, params: { ...e.params, field: format(LABEL[f]) } })}
          </p>
        )
      );
    });
  const color = el.kind === "text" ? el.color : el.kind === "shape" ? (el.fill ?? "#000000") : null;
  return (
    <div className={css.props}>
      {el.kind === "text" && (
        <Group>
          {field("text", { multiline: true, heading: true })}
          {errs("text")}
        </Group>
      )}
      <Group title="L_PROPS_GROUP_BOX">
        <div className={css.pair}>
          {field("x")}
          {field("y")}
        </div>
        {errs("x", "y")}
        <div className={css.pair}>
          {field("w")}
          {field("h")}
        </div>
        {errs("w", "h")}
      </Group>
      {el.kind === "text" && (
        <Group title="L_PROPS_GROUP_FONT">
          <FontFields value={el.font} families={families} onChange={(value) => onChange({ field: "font", value })} onFontsChanged={onFontsChanged} lock={lock}>
            {field("size", { disabled: lock[0] })}
          </FontFields>
          {errs("size")}
          {layouts[el.id]?.fallback && (
            <p className={css.note}>
              <Icon name="warning" />
              {format("L_WARN_FALLBACK")}
            </p>
          )}
        </Group>
      )}
      {color !== null && (
        <Group>
          {field("color", { heading: true, children: <Swatch color={color} commit={commit} /> })}
          {errs("color")}
        </Group>
      )}
      {el.kind === "image" && (
        <Group>
          {field("aiNote", { multiline: true, heading: true })}
          {errs("aiNote")}
        </Group>
      )}
    </div>
  );
}

/** 속성 패널(F8, #props). 요소가 바뀌면 칸·오류를 새로 만든다. */
export function PropsPanel({ element, ...rest }: Props) {
  return (
    <section className={css.pane}>
      <h2 className={css.head}>{format("L_PROPS")}</h2>
      {element ? <Fields key={element.id} el={element} {...rest} /> : <p className={css.empty}>{format("I_PROPS_EMPTY")}</p>}
    </section>
  );
}
