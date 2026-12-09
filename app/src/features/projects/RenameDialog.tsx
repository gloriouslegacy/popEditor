import { useEffect, useId, useRef, useState, type FormEvent, type ReactNode } from "react";
import { projects, type AppError } from "../../ipc";
import { limits } from "../../domain";
import { format, formatError } from "../../ui/messages";
import styles from "./Projects.module.css";

/** 칸 옆에 보일 오류 코드(이름 규칙). 그 밖의 실패는 저장 버튼 근처. */
const FIELD_CODES = ["E_REQUIRED", "E_RANGE", "E_FILENAME"];
/** Windows 파일명 금지 문자(core filename.rs FORBIDDEN). */
const FORBIDDEN = '\\/:*?"<>|';
/** 제어 문자·방향 제어/마크·폭 없는 문자·줄 구분의 코드 포인트 범위(core filename.rs is_bad_char). */
const BAD_RANGES = [
  [0x00, 0x1f],
  [0x7f, 0x9f],
  [0x61c, 0x61c],
  [0x200b, 0x200f],
  [0x2028, 0x202e],
  [0x2066, 0x2069],
  [0xfeff, 0xfeff],
];
const isBadChar = (c: string) => {
  const cp = c.codePointAt(0) ?? 0;
  return FORBIDDEN.includes(c) || BAD_RANGES.some(([lo, hi]) => cp >= lo && cp <= hi);
};
/** Windows 예약 이름(첫 `.` 앞, 끝 공백·점 제거, 대소문자 무시). COM·LPT 는 뒤 한 글자 1~9·¹²³. */
const RESERVED = /^(CON|PRN|AUX|NUL|CONIN\$|CONOUT\$|(COM|LPT)[1-9¹²³])$/i;

/** 화면 즉시 검사(백엔드 rename 이 같은 규칙으로 최종 판정). trim 한 값을 본다. 통과하면 null. */
export function nameError(raw: string): { code: string; params?: Record<string, string | number> } | null {
  const name = raw.trim();
  const field = format("L_PROJECT_NAME");
  if (!name) return { code: "E_REQUIRED", params: { field } };
  const max = limits.projectNameMaxChars;
  const chars = [...name];
  if (chars.length > max) return { code: "E_RANGE", params: { field, min: 1, max } };
  const stem = name.split(".")[0].replace(/[ .]+$/, "");
  if (chars.some(isBadChar) || RESERVED.test(stem) || /[. ]$/.test(name)) return { code: "E_FILENAME" };
  return null;
}

/** 작은 모달 틀: 열리면 첫 입력칸·버튼으로 포커스(입력칸이면 글자 선택), 닫히면 연 버튼으로 돌려줌, Esc 로 onClose, Tab 은 안에서 돈다. */
export function Modal({ title, onClose, children, testId }: { title: string; onClose: () => void; children: ReactNode; testId: string }) {
  const titleId = useId();
  const modal = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  useEffect(() => {
    closeRef.current = onClose;
  });

  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    const first = modal.current?.querySelector<HTMLElement>("input, button");
    first?.focus();
    if (first instanceof HTMLInputElement) first.select();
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
  id: string;
  /** 지금 이름(입력칸 처음 값). */
  name: string;
  /** 저장됐거나 그 사이 프로젝트가 사라졌을 때(null) — 목록을 다시 읽고 닫는다. */
  onDone: () => void;
  onClose: () => void;
  /** AppError 가 아닌 실패(버그)를 E_IPC 문구로 바꾸고 로그한다. */
  toError: (e: unknown) => AppError;
};

/** 이름 변경(F10 #renameDlg): 1~60자·파일명 규칙. 어긋나면 저장하지 않고 칸 옆에 오류, 넣은 값은 그대로. */
export function RenameDialog({ id, name, onDone, onClose, toError }: Props) {
  const [value, setValue] = useState(name);
  const [fieldErr, setFieldErr] = useState<string | null>(null);
  const [saveErr, setSaveErr] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const inputId = useId();

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (saving) return;
    setSaveErr(null);
    const bad = nameError(value);
    setFieldErr(bad && formatError(bad));
    if (bad) return;
    setSaving(true);
    projects
      .rename(id, value.trim())
      .then(onDone)
      .catch((err: unknown) => {
        const appErr = toError(err);
        if (FIELD_CODES.includes(appErr.code)) {
          setFieldErr(formatError({ code: appErr.code, params: { ...appErr.params, field: format("L_PROJECT_NAME") } }));
        } else setSaveErr(formatError(appErr));
        setSaving(false);
      });
  };

  return (
    <Modal title={format("L_RENAME")} onClose={saving ? () => {} : onClose} testId="renameDlg">
      <form className={styles.form} onSubmit={submit} noValidate>
        <div className={styles.field}>
          <label htmlFor={inputId}>{format("L_PROJECT_NAME")}</label>
          <input
            id={inputId}
            className={styles.input}
            value={value}
            onChange={(e) => setValue(e.target.value)}
            aria-invalid={fieldErr ? true : undefined}
            aria-describedby={`${inputId}-hint ${inputId}-err`}
          />
          <small id={`${inputId}-hint`}>{format("L_PROJECT_NAME_HINT", { max: limits.projectNameMaxChars })}</small>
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
