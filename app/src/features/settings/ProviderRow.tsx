import { useId, useRef, useState, type FormEvent, type Ref } from "react";
import type { AppError, AuthMode, ProviderRowDto, settings } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { clearError, getAiState, move, removeKey, saveKey, setAuth, setModel, unlockKeys } from "./aiStore";
import { statusKey } from "./ConnBadge";
import { validateKey } from "./keyInput";
import styles from "./Settings.module.css";

type Row = ProviderRowDto;

const LOGIN: Record<Row["login"], string> = {
  loggedIn: "L_AI_LOGIN_LOGGED_IN",
  expired: "L_AI_LOGIN_EXPIRED",
  loggedOut: "L_AI_LOGIN_LOGGED_OUT",
  checkFailed: "L_AI_LOGIN_CHECK_FAILED",
  checking: "L_AI_LOGIN_CHECKING",
};
const PLAN: Record<Row["plan"], string> = { free: "L_AI_PLAN_FREE", paid: "L_AI_PLAN_PAID", unknown: "L_AI_PLAN_UNKNOWN" };

/** 안내 문구 키는 제공자 id 대문자(L_AI_GUIDE_INSTALL_CLAUDE 등). */
const guideKey = (kind: "INSTALL" | "INSTALL_HELP" | "LOGIN", id: string) => `L_AI_GUIDE_${kind}_${id.toUpperCase()}`;

/** locked: 저장한 키가 하나라도 잠겨 모든 행의 키 저장·삭제가 막힘. */
type Props = { row: Row; index: number; count: number; busy: boolean; locked: boolean };

/** 설정 표 한 행과 그 아래 펼침 칸(F2). 상태·점 색은 백엔드 값을 표시만 하고, 바꾸는 요청은 aiStore 로만 보낸다. */
export function ProviderRow({ row, index, count, busy, locked }: Props) {
  const [guide, setGuide] = useState(false);
  const [more, setMore] = useState<"add" | "del" | null>(null);
  const keyButton = useRef<HTMLButtonElement>(null);
  const form = more === "add" && !locked && row.keyLast4 === null;
  const ask = more === "del" && !locked && row.keyLast4 !== null;
  const toggleMore = () => setMore(form || ask ? null : row.keyLast4 === null ? "add" : "del");
  const closeMore = () => {
    setMore(null);
    keyButton.current?.focus();
  };
  return (
    <>
      <tr>
        <td>
          <div className={styles.cell}>
            <span className={styles.num}>{index + 1}</span>
            <MoveButton id={row.id} dir={-1} disabled={busy || index === 0} />
            <MoveButton id={row.id} dir={1} disabled={busy || index === count - 1} />
          </div>
        </td>
        <td>
          <b>{row.displayName}</b>
          <small className={styles.sub}>
            <i data-testid={`dot_${row.id}`} className={`${styles.dot} ${styles[row.dot]}`} aria-hidden="true" />
            {format(row.login === "checking" ? LOGIN.checking : statusKey(row))}
          </small>
        </td>
        <td>{format(row.installed ? "L_AI_INSTALLED" : "L_AI_NOT_INSTALLED")}</td>
        <td>
          <div className={styles.cell}>
            <span>{format(LOGIN[row.login])}</span>
            <button type="button" className={styles.btn} aria-label={format("L_AI_GUIDE_NAME")} aria-expanded={guide} onClick={() => setGuide((g) => !g)}>
              {format("L_AI_GUIDE")}
            </button>
          </div>
        </td>
        <td>{format(PLAN[row.plan])}</td>
        <td>{format(row.imageInput ? "L_AI_IMAGE_YES" : "L_AI_IMAGE_TEXT")}</td>
        <td>
          <select
            data-testid={`auth_${row.id}`}
            className={styles.input}
            aria-label={format("L_AI_COL_AUTH")}
            value={row.auth}
            disabled={busy}
            onChange={(e) => void setAuth(row.id, e.target.value as AuthMode)}
          >
            <option value="account">{format("L_AI_AUTH_ACCOUNT")}</option>
            <option value="apiKey" disabled={!row.keySupported || row.keyLast4 === null}>
              {format("L_AI_AUTH_API_KEY")}
            </option>
          </select>
        </td>
        <td>
          <KeyCell row={row} busy={busy} locked={locked} expanded={form || ask} onToggle={toggleMore} buttonRef={keyButton} />
        </td>
      </tr>
      <ModelRow row={row} busy={busy} />
      {(!row.installed || guide || form || ask) && (
        <tr>
          <td className={styles.more} colSpan={8}>
            {!row.installed && (
              <div>
                <p>{format(guideKey("INSTALL", row.id))}</p>
                <p className={styles.sub}>{format(guideKey("INSTALL_HELP", row.id))}</p>
              </div>
            )}
            {guide && <p>{format(guideKey("LOGIN", row.id))}</p>}
            {form && <KeyForm row={row} busy={busy} onClose={closeMore} />}
            {ask && <KeyDelete row={row} busy={busy} onClose={closeMore} />}
          </td>
        </tr>
      )}
    </>
  );
}

function MoveButton({ id, dir, disabled }: { id: string; dir: -1 | 1; disabled: boolean }) {
  const name = format(dir < 0 ? "L_MOVE_UP" : "L_MOVE_DOWN");
  return (
    <button type="button" className={`${styles.btn} ${styles.icon}`} aria-label={name} title={name} disabled={disabled} onClick={() => void move(id, dir)}>
      <Icon name={dir < 0 ? "up" : "down"} />
    </button>
  );
}

/** 모델·추론 강도 줄. 바꾸면 바로 저장하고, 실패하면 aiStore 가 저장된 값으로 되돌린 뒤 오류는 표 위가 아니라 이 줄에 보인다. */
function ModelRow({ row, busy }: { row: Row; busy: boolean }) {
  const [failed, setFailed] = useState<AppError | null>(null);
  const errId = `${useId()}-err`;
  const { model, effort, models, efforts } = row.choice;
  const save = async (m: string | null, e: settings.Effort | null) => {
    setFailed(null);
    if (await setModel(row.id, m, e)) return;
    setFailed(getAiState().error);
    clearError();
  };
  const common = { className: styles.input, "aria-describedby": failed ? errId : undefined } as const;
  return (
    <tr className={styles.opts}>
      <td />
      <td colSpan={7}>
        <label>
          {format("L_AI_MODEL")}
          <select {...common} data-testid={`model_${row.id}`} value={model ?? ""} disabled={busy} onChange={(e) => void save(e.target.value || null, effort)}>
            <option value="">{format("L_AI_MODEL_DEFAULT")}</option>
            {models.map((m) => (
              <option key={m}>{m}</option>
            ))}
          </select>
        </label>
        <label>
          {format("L_AI_EFFORT")}
          <select
            {...common}
            data-testid={`effort_${row.id}`}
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
        {failed && (
          <p id={errId} className={styles.err} role="alert">
            {formatError(failed)}
          </p>
        )}
      </td>
    </tr>
  );
}

type KeyCellProps = { row: Row; busy: boolean; locked: boolean; expanded: boolean; onToggle: () => void; buttonRef: Ref<HTMLButtonElement> };

/** API 키 칸: 지원 안 함 / 잠김 / 끝 4자리 / 없음 과 그 상태에서 할 수 있는 버튼 하나. */
function KeyCell({ row, busy, locked, expanded, onToggle, buttonRef }: KeyCellProps) {
  if (!row.keySupported) return <span>{format("L_AI_KEY_UNSUPPORTED")}</span>;
  const common = { ref: buttonRef, type: "button", className: styles.btn } as const;
  if (row.keyLocked) {
    return (
      <div className={styles.cell}>
        <span>{format("L_AI_KEY_LOCKED")}</span>
        <button {...common} data-testid={`unlock_${row.id}`} disabled={busy} onClick={() => void unlockKeys()}>
          {format("L_AI_KEY_UNLOCK")}
        </button>
      </div>
    );
  }
  if (row.keyLast4 !== null) {
    return (
      <div className={styles.cell}>
        <span>{format("L_AI_KEY_SAVED", { tail: row.keyLast4 })}</span>
        <button {...common} data-testid={`keyDel_${row.id}`} aria-expanded={expanded} disabled={busy || locked} onClick={onToggle}>
          {format("L_AI_KEY_DELETE")}
        </button>
      </div>
    );
  }
  return (
    <div className={styles.cell}>
      <span>{format("L_AI_KEY_NONE")}</span>
      <button {...common} data-testid={`keyAdd_${row.id}`} aria-expanded={expanded} disabled={busy || locked} onClick={onToggle}>
        {format("L_AI_KEY_ADD")}
      </button>
    </div>
  );
}

/** 키 삭제 확인. 처음 포커스는 취소, 삭제 요청이 끝나면 성공·실패 모두 닫는다(실패 문구는 표 위). */
function KeyDelete({ row, busy, onClose }: { row: Row; busy: boolean; onClose: () => void }) {
  const text = format("L_AI_KEY_DEL_CONFIRM", { provider: row.displayName });
  return (
    <div role="group" aria-label={text}>
      <p>{text}</p>
      <div className={styles.cell}>
        <button
          type="button"
          data-testid={`keyDelYes_${row.id}`}
          className={`${styles.btn} ${styles.danger}`}
          disabled={busy}
          onClick={() => void removeKey(row.id).then(onClose)}
        >
          {format("L_REMOVE")}
        </button>
        <button type="button" className={styles.btn} autoFocus disabled={busy} onClick={onClose}>
          {format("L_CANCEL")}
        </button>
      </div>
    </div>
  );
}

/** 키 입력. 키 원문은 이 컴포넌트 입력 state 에만 두고, 저장 성공·취소로 닫히면 함께 사라진다. */
function KeyForm({ row, busy, onClose }: { row: Row; busy: boolean; onClose: () => void }) {
  const [key, setKey] = useState("");
  const [failed, setFailed] = useState<AppError | null>(null);
  const id = useId();
  const bad = key === "" ? null : validateKey(key);
  const error = bad ?? failed;
  const save = async (e: FormEvent) => {
    e.preventDefault();
    setFailed(null);
    if (await saveKey(row.id, key)) {
      onClose();
      return;
    }
    // 고쳐 다시 저장할 수 있게 값은 남기고, 오류는 표 위가 아니라 이 칸 아래로 옮겨 보인다.
    setFailed(getAiState().error);
    clearError();
  };
  return (
    <form onSubmit={(e) => void save(e)}>
      <label htmlFor={id}>{format("L_AI_KEY_LABEL", { provider: row.displayName })}</label>
      <div className={styles.cell}>
        <input
          id={id}
          type="password"
          data-testid={`key_${row.id}`}
          className={styles.input}
          value={key}
          autoFocus
          autoComplete="new-password"
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          aria-invalid={error !== null}
          aria-describedby={error ? `${id}-err` : undefined}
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
        <p id={`${id}-err`} className={styles.err} role="alert">
          {formatError(error)}
        </p>
      )}
    </form>
  );
}
