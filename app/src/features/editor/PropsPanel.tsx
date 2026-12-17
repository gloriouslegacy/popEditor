import { useId, useState, type ReactNode } from "react";
import type { Layouts } from "../../canvas";
import type { Element } from "../../domain";
import type { fonts } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { checkField, type FieldError, type FieldValue, type InputField } from "./fieldRules";
import { FontFields, type FontLock } from "./FontFields";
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
  /** 빈 칸 자리표시 문구 키. */
  hint?: string;
  /** 칸 아래 보조 글 문구 키(aria-describedby 로 이음). */
  help?: string;
  children?: ReactNode;
}

/** 라벨 + 입력칸. 칸을 떠날 때(입력칸은 Enter 도) 검사, 요소 값이 바뀌면 입력 중 글자를 새 값으로 맞춘다. */
function Field({ el, field, errId, invalid, commit, multiline, heading, disabled, hint, help, children }: FieldProps) {
  const id = useId();
  const helpId = `${id}-help`;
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
    "aria-describedby": [help && helpId, invalid && errId].filter(Boolean).join(" ") || undefined,
    placeholder: hint && format(hint),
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
      {help && (
        <p id={helpId} className={css.label}>
          {format(help)}
        </p>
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
          {field("aiNote", { multiline: true, heading: true, hint: "L_FIELD_AI_NOTE_HINT", help: "I_FIELD_AI_NOTE_HELP" })}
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
