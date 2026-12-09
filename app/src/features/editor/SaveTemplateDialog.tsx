import { useEffect, useId, useRef, useState, type FormEvent, type ReactNode } from "react";
import { templates, type AppError } from "../../ipc";
import { limits, type Design } from "../../domain";
import { format, formatError } from "../../ui/messages";
import styles from "./Editor.module.css";

/** 칸 옆에 보일 오류 코드(이름 규칙·중복). 그 밖의 실패는 저장 버튼 근처. */
const FIELD_CODES = ["E_REQUIRED", "E_RANGE", "E_DUP_NAME"];
/** 템플릿 이름 길이: 백엔드 templates 가 프리셋 이름 한계(1~40)를 그대로 쓴다. */
const MIN = limits.presetNameMinChars;
const MAX = limits.presetNameMaxChars;

/** 화면 즉시 검사(백엔드 templates_save 가 최종 판정). trim 한 값을 본다. 통과하면 null. */
export function templateNameError(raw: string): { code: string; params: Record<string, string | number> } | null {
  const name = raw.trim();
  const field = format("L_TEMPLATE_NAME");
  if (!name) return { code: "E_REQUIRED", params: { field } };
  if ([...name].length > MAX) return { code: "E_RANGE", params: { field, min: MIN, max: MAX } };
  return null;
}

// shortcut: projects/RenameDialog.tsx 의 Modal 과 같은 틀의 복사본(다른 feature 내부 import 금지), 공용 위치가 정해지면 합친다.
/** 작은 모달 틀: 열리면 첫 입력칸·버튼으로 포커스, 닫히면 연 버튼으로 돌려줌, Esc 로 onClose, Tab 은 안에서 돈다. */
export function Modal({ title, onClose, children, testId }: { title: string; onClose: () => void; children: ReactNode; testId: string }) {
  const titleId = useId();
  const modal = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  useEffect(() => {
    closeRef.current = onClose;
  });

  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    modal.current?.querySelector<HTMLElement>("input, button")?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeRef.current();
      if (e.key !== "Tab" || !modal.current) return;
      const items = [...modal.current.querySelectorAll<HTMLElement>("button:enabled, input:enabled")];
      const at = items.indexOf(document.activeElement as HTMLElement);
      const edge = e.shiftKey ? 0 : items.length - 1;
      if (at !== -1 && at !== edge) return;
      e.preventDefault();
      items[e.shiftKey ? items.length - 1 : 0]?.focus();
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      opener?.focus();
    };
  }, []);

  return (
    <div className={styles.backdrop}>
      <div ref={modal} className={styles.modal} role="dialog" aria-modal="true" aria-labelledby={titleId} data-testid={testId}>
        <h2 id={titleId}>{title}</h2>
        {children}
      </div>
    </div>
  );
}

type Props = {
  /** 저장할 시안(지금 보이는 것). */
  design: Design;
  /** 저장됨 — 저장한 이름(trim 뒤)을 넘기고 닫는다. */
  onSaved: (name: string) => void;
  onClose: () => void;
  /** AppError 가 아닌 실패(버그)를 E_IPC 로 바꾸고 로그한다. */
  toError: (e: unknown) => AppError;
};

/** 내 템플릿 저장(F4 #saveTpl): 이름 1~40자(필수). 어긋나면 저장하지 않고 칸 옆에 오류, 넣은 값은 그대로. */
export function SaveTemplateDialog({ design, onSaved, onClose, toError }: Props) {
  const [value, setValue] = useState("");
  const [fieldErr, setFieldErr] = useState<string | null>(null);
  const [saveErr, setSaveErr] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const inputId = useId();

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (saving) return;
    setSaveErr(null);
    const bad = templateNameError(value);
    setFieldErr(bad && formatError(bad));
    if (bad) return;
    const name = value.trim();
    setSaving(true);
    templates
      .save(name, design)
      .then(() => onSaved(name))
      .catch((err: unknown) => {
        const appErr = toError(err);
        if (FIELD_CODES.includes(appErr.code)) {
          setFieldErr(formatError({ code: appErr.code, params: { ...appErr.params, field: format("L_TEMPLATE_NAME") } }));
        } else setSaveErr(formatError(appErr));
        setSaving(false);
      });
  };

  return (
    <Modal title={format("L_EDITOR_SAVE_TEMPLATE")} onClose={saving ? () => {} : onClose} testId="saveTplDlg">
      <form className={styles.form} onSubmit={submit} noValidate>
        <div className={styles.field}>
          <label htmlFor={inputId}>{format("L_TEMPLATE_NAME")}</label>
          <input
            id={inputId}
            className={styles.input}
            value={value}
            onChange={(e) => setValue(e.target.value)}
            aria-invalid={fieldErr ? true : undefined}
            aria-describedby={`${inputId}-hint ${inputId}-err`}
          />
          <small id={`${inputId}-hint`}>{format("L_PROJECT_NAME_HINT", { max: MAX })}</small>
          {fieldErr && (
            <p id={`${inputId}-err`} className={styles.err} role="alert">
              {fieldErr}
            </p>
          )}
        </div>
        {saveErr && (
          <p className={styles.err} role="alert">
            {saveErr}
          </p>
        )}
        <div className={styles.row}>
          <button type="button" className={styles.btn} onClick={onClose} disabled={saving}>
            {format("L_CANCEL")}
          </button>
          <button type="submit" className={styles.primary} disabled={saving}>
            {format("L_SAVE")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
