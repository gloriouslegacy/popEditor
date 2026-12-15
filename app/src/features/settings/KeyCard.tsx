import { useId, useRef, useState, type FormEvent } from "react";
import type { AppError, settings } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { removeKey, saveKey, unlockKeys } from "./aiStore";
import { actName, takeError, type CardProps } from "./cardKit";
import { connName } from "./connText";
import { validateKey } from "./keyInput";
import { ModelPick } from "./ModelPick";
import styles from "./SubCard.module.css";

type KeyConnId = settings.KeyConnId;

/** API 키 연결 한 줄(F12·F2): 키 없음 / 끝 4자리 / 잠김. 키 원문은 입력 칸 state 에만 두고 화면에는 끝 4자리만. */
export function KeyCard({ conn, busy, locked, listFailed }: CardProps) {
  const [open, setOpen] = useState<"add" | "del" | null>(null);
  const [failed, setFailed] = useState<AppError | null>(null);
  const addBtn = useRef<HTMLButtonElement>(null);
  const id = conn.id as KeyConnId;
  const name = connName(id);
  const has = conn.keyLast4 !== null;
  const form = open === "add" && !locked;
  const ask = open === "del" && !locked && has;
  const close = () => {
    setOpen(null);
    addBtn.current?.focus();
  };
  const run = async (req: () => Promise<void>) => {
    setFailed(null);
    await req();
    setFailed(takeError());
  };
  const btn = { type: "button", className: styles.btn } as const;
  return (
    <li className={`${styles.card} ${styles.key}`} data-testid={`keyCard_${id}`}>
      <b>{name}</b>
      <span className={has ? styles.num : styles.dim} data-testid={`keyState_${id}`} aria-live="polite">
        {format(conn.keyLocked ? "L_AI_KEY_LOCKED" : has ? "L_AI_KEY_SAVED" : "L_AI_KEY_EMPTY", { tail: conn.keyLast4 ?? "" })}
      </span>
      <div className={styles.acts}>
        {conn.keyLocked ? (
          <button {...btn} data-testid={`unlock_${id}`} aria-label={actName(name, "L_AI_KEY_UNLOCK")} disabled={busy} onClick={() => void run(unlockKeys)}>
            {format("L_AI_KEY_UNLOCK")}
          </button>
        ) : (
          <>
            <button
              {...btn}
              ref={addBtn}
              data-testid={`keyAdd_${id}`}
              aria-label={actName(name, "L_AI_KEY_ADD")}
              aria-expanded={form}
              disabled={busy || locked}
              onClick={() => setOpen(form ? null : "add")}
            >
              {format("L_AI_KEY_ADD")}
            </button>
            {has && (
              <button {...btn} data-testid={`keyDel_${id}`} aria-label={actName(name, "L_AI_KEY_DELETE")} aria-expanded={ask} disabled={busy || locked} onClick={() => setOpen("del")}>
                {format("L_AI_KEY_DELETE")}
              </button>
            )}
          </>
        )}
      </div>
      {form && <KeyForm id={id} name={name} busy={busy} onClose={close} />}
      {ask && <KeyDelete id={id} name={name} busy={busy} onYes={() => void run(() => removeKey(id)).then(close)} onClose={close} />}
      {has && <ModelPick conn={conn} busy={busy} listFailed={listFailed} />}
      {failed && (
        <p className={`${styles.more} ${styles.err}`} role="alert">
          {formatError(failed)}
        </p>
      )}
    </li>
  );
}

type DeleteProps = { id: KeyConnId; name: string; busy: boolean; onYes: () => void; onClose: () => void };

/** 키 삭제는 그 자리에서 한 번 확인(삭제·취소)한 뒤에만(F2). 처음 포커스는 취소. */
function KeyDelete({ id, name, busy, onYes, onClose }: DeleteProps) {
  const text = format("L_AI_KEY_DEL_CONFIRM", { provider: name });
  return (
    <div className={`${styles.more} ${styles.panel}`} role="group" aria-label={text}>
      <p>{text}</p>
      <div className={styles.row}>
        <button type="button" data-testid={`keyDelYes_${id}`} className={styles.btn} disabled={busy} onClick={onYes}>
          {format("L_REMOVE")}
        </button>
        <button type="button" className={styles.btn} autoFocus disabled={busy} onClick={onClose}>
          {format("L_CANCEL")}
        </button>
      </div>
    </div>
  );
}

type FormProps = { id: KeyConnId; name: string; busy: boolean; onClose: () => void };

/**
 * 키 입력. 원문은 이 입력 state 에만 두고, 저장 성공·취소로 닫히면 함께 사라진다. 실패하면 고쳐 다시 저장할 수 있게 남긴다.
 * 칸은 value 를 주지 않는다 — 제어 입력이면 React 가 원문을 DOM `value` 속성에도 써 넣는다.
 */
function KeyForm({ id, name, busy, onClose }: FormProps) {
  const [key, setKey] = useState("");
  const [failed, setFailed] = useState<AppError | null>(null);
  const inputId = useId();
  const bad = key === "" ? null : validateKey(key);
  const error = bad ?? failed;
  const save = async (e: FormEvent) => {
    e.preventDefault();
    setFailed(null);
    if (await saveKey(id, key)) onClose();
    else setFailed(takeError());
  };
  return (
    <form className={`${styles.more} ${styles.panel}`} onSubmit={(e) => void save(e)}>
      <label htmlFor={inputId}>{format("L_AI_KEY_LABEL", { provider: name })}</label>
      <div className={styles.row}>
        <input
          id={inputId}
          type="password"
          data-testid={`key_${id}`}
          className={styles.input}
          autoFocus
          autoComplete="new-password"
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          aria-invalid={error !== null}
          aria-describedby={error ? `${inputId}-err` : undefined}
          onChange={(e) => {
            setKey(e.target.value);
            setFailed(null);
          }}
        />
        <button type="submit" className={`${styles.btn} ${styles.pri}`} disabled={busy || key === "" || bad !== null}>
          {format("L_SAVE")}
        </button>
        <button type="button" className={styles.btn} disabled={busy} onClick={onClose}>
          {format("L_CANCEL")}
        </button>
      </div>
      {error && (
        <p id={`${inputId}-err`} className={styles.err} role="alert">
          {formatError(error)}
        </p>
      )}
    </form>
  );
}
