import { useId, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { flushSync } from "react-dom";
import type { AppError, settings } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { useMenuButton } from "../../ui/useMenuButton";
import { removeKey, saveKey, unlockKeys } from "./aiStore";
import { actName, takeError, type CardProps } from "./cardKit";
import { connName } from "./connText";
import { validateKey } from "./keyInput";
import { ModelPick } from "./ModelPick";
import styles from "./SubCard.module.css";
import { ProviderLogo } from "./usage/ProviderLogo";

type KeyConnId = settings.KeyConnId;

const LOGO: Record<KeyConnId, settings.UsageProvider> = { anthropic: "claude", openai: "codex", google: "agy" };

/** API 키 연결 한 줄(F12·F2·F21): 로고·이름·상태(키 없음 / 끝 4자리 / 잠김)·`API 키 등록`·`⋯`(키 삭제). 키 원문은 입력 칸 state 에만 두고 화면에는 끝 4자리만. */
export function KeyCard({ conn, busy, locked, listFailed }: CardProps) {
  const [open, setOpen] = useState<"add" | "del" | null>(null);
  const [failed, setFailed] = useState<AppError | null>(null);
  const row = useRef<HTMLLIElement>(null);
  const addBtn = useRef<HTMLButtonElement>(null);
  const id = conn.id as KeyConnId;
  const name = connName(id);
  const has = conn.keyLast4 !== null;
  const form = open === "add" && !locked;
  const ask = open === "del" && !locked && has;
  // 삭제 확인 줄은 등록·`⋯` 버튼 자리를 차지하므로, 닫고 다시 그린 뒤에 포커스를 옮긴다. `⋯` 가 없으면(키 삭제됨) 등록 버튼으로.
  const close = (toMore: boolean) => {
    flushSync(() => setOpen(null));
    ((toMore && row.current?.querySelector<HTMLButtonElement>('[aria-haspopup="menu"]')) || addBtn.current)?.focus();
  };
  const run = async (req: () => Promise<void>) => {
    setFailed(null);
    await req();
    setFailed(takeError());
  };
  const btn = { type: "button", className: styles.btn } as const;
  return (
    <li ref={row} className={styles.card} data-testid={`keyCard_${id}`}>
      <ProviderLogo provider={LOGO[id]} />
      <div className={styles.name}>
        <b>{name}</b>
        <small>{format("L_CONN_TAG_KEY")}</small>
      </div>
      <span className={has ? styles.num : styles.dim} data-testid={`keyState_${id}`} aria-live="polite">
        {format(conn.keyLocked ? "L_AI_KEY_LOCKED" : has ? "L_AI_KEY_SAVED" : "L_AI_KEY_EMPTY", { tail: conn.keyLast4 ?? "" })}
      </span>
      {ask ? (
        <KeyDelete id={id} name={name} busy={busy} onYes={() => void run(() => removeKey(id)).then(() => close(true))} onClose={() => close(true)} />
      ) : conn.keyLocked ? (
        <>
          <button {...btn} data-testid={`unlock_${id}`} aria-label={actName(name, "L_AI_KEY_UNLOCK")} disabled={busy} onClick={() => void run(unlockKeys)}>
            {format("L_AI_KEY_UNLOCK")}
          </button>
          <span />
        </>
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
          {has ? <KeyMenu label={format("L_ITEM_MORE", { name })} busy={busy || locked} onDelete={() => setOpen("del")} /> : <span />}
        </>
      )}
      {form && <KeyForm id={id} name={name} busy={busy} onClose={() => close(false)} />}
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

/** `⋯` 메뉴(항목은 `키 삭제` 하나, 동작은 `useMenuButton`). busy 면 열리지 않는다(키링 잠김 포함). */
function KeyMenu({ label, busy, onDelete }: { label: string; busy: boolean; onDelete: () => void }) {
  const m = useMenuButton(busy);
  return (
    <div {...m.wrapProps}>
      <button {...m.buttonProps} className={`${styles.btn} ${styles.icon}`} aria-label={label}>
        <Icon name="dots" />
      </button>
      {m.open && (
        <ul {...m.menuProps} aria-label={label}>
          <li role="none">
            <button type="button" role="menuitem" className={styles.item} onClick={m.pick(onDelete)}>
              {format("L_KEY_DELETE_MENU")}
            </button>
          </li>
        </ul>
      )}
    </div>
  );
}

/** 키 삭제는 그 줄 안에서 한 번 확인(삭제·취소)한 뒤에만(F2·F21). 처음 포커스는 취소, Esc 는 취소(설정 창은 닫지 않음). */
function KeyDelete({ id, name, busy, onYes, onClose }: DeleteProps) {
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    if (!busy) onClose();
  };
  return (
    <div className={styles.ask} role="group" aria-label={format("L_AI_KEY_DEL_CONFIRM", { provider: name })} onKeyDown={onKey}>
      {format("I_KEY_DELETE_ASK")}
      <button type="button" data-testid={`keyDelYes_${id}`} className={styles.btn} disabled={busy} onClick={onYes}>
        {format("L_REMOVE")}
      </button>
      <button type="button" className={styles.btn} autoFocus disabled={busy} onClick={onClose}>
        {format("L_CANCEL")}
      </button>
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
