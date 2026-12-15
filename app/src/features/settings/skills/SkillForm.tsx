import { useId, useRef, useState, type ChangeEvent, type KeyboardEvent, type ReactNode } from "react";
import { AppError, type skills } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { Modal } from "../../../ui/Modal";
import { format, formatError } from "../../../ui/messages";
import { shownDescription, shownTitle } from "./skillRules";
import styles from "./Skills.module.css";
import { refresh, save } from "./skillsStore";

/** 폼을 여는 방법. 편집·복제는 `skills.get` 으로 받은 본문과 이름 칸에 미리 넣을 이름을 가진다. */
export type FormStart = { mode: "new" } | { mode: "edit" | "copy"; doc: skills.SkillDoc; name: string };

type Draft = Omit<skills.SkillInput, "original" | "overwrite">;
type Field = "name" | "title" | "description" | "body" | "where";

const HEAD = { new: "L_SKILL_FORM_NEW", edit: "L_SKILL_FORM_EDIT", copy: "L_SKILL_FORM_DUPLICATE" };
/** 백엔드·사전 검사 params.field → 라벨 키. `skills`(내 스킬 개수)는 폼 칸이 아니라 아래 상자에 보인다. */
const LABEL: Record<string, string> = {
  name: "L_FIELD_NAME",
  title: "L_FIELD_SKILL_TITLE",
  description: "L_FIELD_SKILL_DESC",
  body: "L_FIELD_SKILL_BODY",
  where: "L_FIELD_SKILL_WHERE",
  skills: "L_FIELD_SKILLS",
};
const FIELDS: readonly string[] = ["name", "title", "description", "body", "where"];
const WHEN: [skills.SkillWhen, string][] = [["manual", "L_SKILL_WHEN_MANUAL"], ["auto", "L_SKILL_WHEN_AUTO"]];
const WHERE: [skills.SkillWhere, string][] = [["generate", "L_SKILL_WHERE_GENERATE"], ["edit", "L_SKILL_WHERE_EDIT"]];
const BLANK: Draft = { name: "", title: "", description: "", body: "", when: "manual", where: ["generate", "edit"] };

const draftOf = (s: FormStart): Draft =>
  s.mode === "new"
    ? BLANK
    : { name: s.name, title: shownTitle(s.doc), description: shownDescription(s.doc), body: s.doc.body, when: s.doc.when, where: s.doc.where };

/** 오류를 보일 칸. 기본 스킬과 같은 이름(E_DUP_NAME)은 field 가 없어도 이름 칸의 오류다. */
const fieldOf = (e: AppError | null): Field | null =>
  e?.code === "E_DUP_NAME" ? "name" : FIELDS.includes(e?.params.field ?? "") ? (e?.params.field as Field) : null;

const errorText = (e: AppError): string => {
  const label = LABEL[e.params.field ?? ""];
  return formatError({ code: e.code, params: label ? { ...e.params, field: label } : e.params });
};

/**
 * Esc·Tab 은 이 창 안에서 끝낸다. 설정 창·Modal 은 document 에서 받아 각자 가두는데, 둘 다 textarea 를 모르고
 * 설정 창이 먼저 받아 창 밖으로 보내므로 React 루트에서 멈추고 여기서 가둔다.
 */
const modalKeys = (close: () => void) => (e: KeyboardEvent<HTMLDivElement>) => {
  if (e.key !== "Escape" && e.key !== "Tab") return;
  e.stopPropagation();
  if (e.key === "Escape") return close();
  const items = [...e.currentTarget.querySelectorAll<HTMLElement>("input:enabled, textarea:enabled, button:enabled")];
  const at = items.indexOf(document.activeElement as HTMLElement);
  if (at !== -1 && at !== (e.shiftKey ? 0 : items.length - 1)) return;
  e.preventDefault();
  items[e.shiftKey ? items.length - 1 : 0]?.focus();
};

type Props = { start: FormStart; onSaved: (row?: skills.SkillRow) => void; onClose: () => void };

/** 스킬 새로 만들기·편집(이름 바꾸기)·복제 폼(F15). 저장 경계 검사는 백엔드, 사전 검사·백엔드 오류는 칸 옆에. */
export function SkillForm({ start, onSaved, onClose }: Props) {
  const [draft, setDraft] = useState<Draft>(() => draftOf(start));
  const [error, setError] = useState<AppError | null>(null);
  const [saving, setSaving] = useState(false);
  const [asking, setAsking] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const close = () => !saving && onClose();
  const bad = fieldOf(error);
  const name = draft.name.trim();

  const submit = async (overwrite: boolean) => {
    if (saving) return;
    setAsking(false);
    setError(null);
    setSaving(true);
    try {
      const original = start.mode === "edit" ? start.doc.name : null;
      const trimmed = { name, title: draft.title.trim(), description: draft.description.trim() };
      const outcome = await save({ ...draft, ...trimmed, original, overwrite });
      if (outcome?.status === "saved") onSaved(outcome.row);
      else if (outcome?.status === "exists") setAsking(true);
    } catch (e) {
      if (!(e instanceof AppError)) throw e;
      setError(e);
      // 다른 이름 위에 덮어쓰면 새 폴더에 쓴 뒤 옛 폴더를 지우다 실패할 수 있어, 목록을 실제 상태로 다시 읽는다.
      if (e.code === "E_SAVE") void refresh();
      const at = fieldOf(e);
      if (at) form.current?.querySelector<HTMLElement>(`[name="${at}"]`)?.focus();
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <div className={styles.wide} onKeyDown={modalKeys(close)}>
        <Modal title={format(HEAD[start.mode])} onClose={close} testId="skillForm">
          <form
            ref={form}
            className={styles.form}
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              void submit(false);
            }}
          >
            <Fields draft={draft} put={(patch) => setDraft((d) => ({ ...d, ...patch }))} error={bad ? error : null} />
            {error && !bad && (
              <div className={`${styles.note} ${styles.bad}`} role="alert">
                <Icon name="warning" />
                <p>{errorText(error)}</p>
              </div>
            )}
            <div className={styles.actions}>
              <button type="button" className={styles.btn} onClick={close}>
                {format("L_CANCEL")}
              </button>
              <button type="submit" className={`${styles.btn} ${styles.pri}`} aria-disabled={saving}>
                {format(saving ? "L_SKILL_SAVING" : "L_SAVE")}
              </button>
            </div>
          </form>
        </Modal>
      </div>
      {asking && <SameName name={name} onYes={() => void submit(true)} onNo={() => setAsking(false)} />}
    </>
  );
}

type FieldsProps = { draft: Draft; put: (patch: Partial<Draft>) => void; error: AppError | null };

/** 폼 칸: 이름·제목 / 설명 / 본문 / 쓰는 때·쓰는 곳. `error` 는 칸에 붙는 오류 하나. */
function Fields({ draft, put, error }: FieldsProps) {
  const id = useId();
  const at = fieldOf(error);
  const fld = (field: Field) => ({ id: `${id}${field}`, field, error: at === field ? error : null });
  const whereErr = at === "where" ? `${id}where-err` : undefined;
  const toggle = (v: skills.SkillWhere, on: boolean) =>
    put({ where: WHERE.map(([w]) => w).filter((w) => (w === v ? on : draft.where.includes(w))) });
  const nameHint = (
    <>
      {format("L_SKILL_NAME_HINT")}
      <br />
      {format("L_SKILL_NAME_HINT_FOLDER")}
    </>
  );
  return (
    <>
      <div className={styles.two}>
        <Fld {...fld("name")} value={draft.name} onChange={(v) => put({ name: v })} hint={nameHint} />
        <Fld {...fld("title")} value={draft.title} onChange={(v) => put({ title: v })} />
      </div>
      <Fld {...fld("description")} value={draft.description} onChange={(v) => put({ description: v })} />
      <Fld {...fld("body")} value={draft.body} onChange={(v) => put({ body: v })} textarea />
      <div className={styles.two}>
        <fieldset className={styles.set}>
          <legend>{format("L_FIELD_SKILL_WHEN")}</legend>
          {WHEN.map(([v, key]) => (
            <label key={v} className={styles.opt}>
              <input type="radio" name="when" checked={draft.when === v} onChange={() => put({ when: v })} />
              {format(key)}
            </label>
          ))}
          <small>{format("L_SKILL_WHEN_HINT")}</small>
        </fieldset>
        <fieldset className={styles.set}>
          <legend>{format("L_FIELD_SKILL_WHERE")}</legend>
          {WHERE.map(([v, key]) => (
            <label key={v} className={styles.opt}>
              <input
                type="checkbox"
                name="where"
                checked={draft.where.includes(v)}
                aria-invalid={whereErr !== undefined}
                aria-describedby={whereErr}
                onChange={(e) => toggle(v, e.target.checked)}
              />
              {format(key)}
            </label>
          ))}
          {whereErr && error && <FieldError id={whereErr} error={error} />}
        </fieldset>
      </div>
    </>
  );
}

const FieldError = ({ id, error }: { id: string; error: AppError }) => (
  <p id={id} className={styles.err}>
    {errorText(error)}
  </p>
);

type FldProps = {
  id: string;
  field: Field;
  error: AppError | null;
  value: string;
  onChange: (v: string) => void;
  hint?: ReactNode;
  textarea?: boolean;
};

/** 글 칸 하나: 보이는 라벨·도움말·칸 아래 오류(aria-describedby·aria-invalid). */
function Fld({ id, field, error, value, onChange, hint, textarea }: FldProps) {
  const described = [hint && `${id}-hint`, error && `${id}-err`].filter(Boolean).join(" ") || undefined;
  const props = {
    id,
    name: field,
    value,
    "aria-invalid": error !== null,
    "aria-describedby": described,
    onChange: (e: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => onChange(e.target.value),
  };
  return (
    <div className={styles.fld}>
      <label htmlFor={id}>{format(LABEL[field])}</label>
      {textarea ? <textarea {...props} /> : <input {...props} autoComplete="off" spellCheck={field !== "name"} />}
      {hint && <small id={`${id}-hint`}>{hint}</small>}
      {error && <FieldError id={`${id}-err`} error={error} />}
    </div>
  );
}

type SameNameProps = { name: string; onYes: () => void; onNo: () => void };

/** 같은 이름의 내 스킬이 있을 때(`exists`) 덮어쓸지 묻는다(F15). Esc·취소는 이 확인창만 닫고 폼은 그대로. */
const SameName = ({ name, onYes, onNo }: SameNameProps) => (
  <div onKeyDown={modalKeys(onNo)}>
    <Modal title={format("L_SKILL_SAME_NAME_TITLE")} onClose={onNo} testId="skillSameName">
      <p>{format("I_SKILL_SAME_NAME", { name })}</p>
      <div className={styles.actions}>
        <button type="button" className={styles.btn} onClick={onNo}>
          {format("L_CANCEL")}
        </button>
        <button type="button" className={`${styles.btn} ${styles.pri}`} onClick={onYes}>
          {format("L_SKILL_OVERWRITE")}
        </button>
      </div>
    </Modal>
  </div>
);
