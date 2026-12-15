import { useId, useRef, useState, type FormEvent } from "react";
import type { AppError, settings } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { clearError, getAiState, removeKey, saveKey, setModel, unlockKeys } from "./aiStore";
import { validateKey } from "./keyInput";
import styles from "./SubCard.module.css";

type KeyConnId = settings.KeyConnId;

/** locked: 키링이 잠겨 모든 연결의 키 조작이 막힘(overview.keyLocked). listFailed: 모델 목록 조회 실패(overview.modelsFailed). */
export type CardProps = { conn: settings.ConnRow; busy: boolean; locked: boolean; listFailed: boolean };

export const connName = (id: settings.ConnId) => format(`L_CONN_${id.toUpperCase()}`);
export const actName = (name: string, key: string) => format("L_SUB_ACTION", { name, action: format(key) });

/** aiStore 가 남긴 실패를 꺼낸다 — 절 위가 아니라 그 카드에 한 번만 보이도록 지운다. */
export function takeError(): AppError | null {
  const e = getAiState().error;
  if (e) clearError();
  return e;
}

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

/**
 * 연결별 모델·추론 강도(F12). 바꾸면 바로 저장하고, 실패하면 aiStore 가 저장된 값으로 되돌린 뒤 오류는 이 칸 아래.
 * HTTP 연결의 model null 은 고정 목록 첫 모델로 실행되므로 그 모델로 보인다.
 */
export function ModelPick({ conn, busy, listFailed }: Omit<CardProps, "locked">) {
  const [failed, setFailed] = useState<AppError | null>(null);
  const errId = `${useId()}-err`;
  const name = connName(conn.id);
  const { model, effort, models, efforts } = conn.choice;
  const save = async (m: string | null, e: settings.Effort | null) => {
    setFailed(null);
    if (!(await setModel(conn.id, m, e))) setFailed(takeError());
  };
  const common = { className: styles.input, "aria-describedby": failed ? errId : undefined } as const;
  return (
    <div className={`${styles.more} ${styles.pick}`}>
      <div className={styles.row}>
        <label>
          {format("L_AI_MODEL")}
          <select {...common} data-testid={`model_${conn.id}`} aria-label={actName(name, "L_AI_MODEL")} value={model ?? models[0] ?? ""} disabled={busy} onChange={(e) => void save(e.target.value, effort)}>
            {models.map((m) => (
              <option key={m}>{m}</option>
            ))}
          </select>
        </label>
        <label>
          {format("L_AI_EFFORT")}
          <select
            {...common}
            data-testid={`effort_${conn.id}`}
            aria-label={actName(name, "L_AI_EFFORT")}
            value={effort ?? ""}
            disabled={busy || efforts.length === 0}
            onChange={(e) => void save(model, e.target.value as settings.Effort)}
          >
            {efforts.length === 0 && <option value="">{format("L_AI_EFFORT_UNSUPPORTED")}</option>}
            {efforts.map((v) => (
              <option key={v} value={v}>
                {format(`L_AI_EFFORT_${v.toUpperCase()}`)}
              </option>
            ))}
          </select>
        </label>
      </div>
      {listFailed && <p className={styles.hint}>{format("L_AI_MODELS_FAILED")}</p>}
      {failed && (
        <p id={errId} className={styles.err} role="alert">
          {formatError(failed)}
        </p>
      )}
    </div>
  );
}
