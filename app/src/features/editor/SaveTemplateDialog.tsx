import { useId, useState, type FormEvent } from "react";
import { templates, type AppError } from "../../ipc";
import { limits, type Design } from "../../domain";
import { format, formatError, getLanguage } from "../../ui/messages";
import { Modal } from "../../ui/Modal";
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
      .save(name, design, getLanguage())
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
