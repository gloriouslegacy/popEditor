import { useState } from "react";
import type { AuthMode, ProviderRowDto } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { getAiState, move, removeKey, saveKey, setAuth } from "./aiStore";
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

// shortcut: DTO 에 키 지원 여부 칸이 없어 키 env 가 없는 제공자(백엔드 ai/keys.rs 의 agy)를 id 로 적는다, ProviderRowDto 에 칸이 생기면 그 값으로 바꾼다.
const KEY_UNSUPPORTED = new Set(["agy"]);

/** 안내 문구 키는 제공자 id 대문자(L_AI_GUIDE_INSTALL_CLAUDE 등). */
const guideKey = (kind: "INSTALL" | "LOGIN", id: string) => `L_AI_GUIDE_${kind}_${id.toUpperCase()}`;

type Props = { row: Row; index: number; count: number; busy: boolean };

/** 설정 표 한 행(F2). 상태·점 색은 백엔드 값을 표시만 하고, 바꾸는 요청은 aiStore 로만 보낸다. */
export function ProviderRow({ row, index, count, busy }: Props) {
  const [guide, setGuide] = useState(false);
  return (
    <tr>
      <td>
        {index + 1}{" "}
        <button type="button" className={styles.sm} aria-label={format("L_MOVE_UP")} disabled={busy || index === 0} onClick={() => void move(row.id, -1)}>
          ▲
        </button>{" "}
        <button
          type="button"
          className={styles.sm}
          aria-label={format("L_MOVE_DOWN")}
          disabled={busy || index === count - 1}
          onClick={() => void move(row.id, 1)}
        >
          ▼
        </button>
      </td>
      <td>
        <b>{row.displayName}</b>
        <small className={styles.sub}>
          <code>{row.id}</code>
        </small>
      </td>
      <td>
        {row.installed ? format("L_AI_INSTALLED") : <span className={styles.dim}>{format("L_AI_NOT_INSTALLED")}</span>}
        {!row.installed && <div className={styles.guide}>{format(guideKey("INSTALL", row.id))}</div>}
      </td>
      <td>
        <i data-testid={`dot_${row.id}`} className={`${styles.dot} ${styles[row.dot]}`} aria-hidden="true" />
        {format(LOGIN[row.login])}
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
          <option value="apiKey" disabled={row.keyLast4 === null}>
            {format("L_AI_AUTH_API_KEY")}
          </option>
        </select>{" "}
        <button type="button" className={styles.sm} aria-expanded={guide} onClick={() => setGuide((g) => !g)}>
          {format("L_AI_GUIDE")}
        </button>
        {guide && <div className={styles.guide}>{format(guideKey("LOGIN", row.id))}</div>}
        <KeyField row={row} busy={busy} />
      </td>
    </tr>
  );
}

/** 키 저장·삭제. 키 원문은 이 컴포넌트 입력 state 에만 두고, 저장 성공 뒤 비운다. 표시는 keyLast4 만. */
function KeyField({ row, busy }: { row: Row; busy: boolean }) {
  const [key, setKey] = useState("");
  if (KEY_UNSUPPORTED.has(row.id)) return <small className={styles.sub}>{format("L_AI_KEY_UNSUPPORTED")}</small>;

  const bad = key === "" ? null : validateKey(key);
  const placeholder = format("L_AI_KEY_PLACEHOLDER", { provider: row.displayName });
  const save = async () => {
    await saveKey(row.id, key);
    // 실패면 고쳐 다시 저장할 수 있게 남긴다(오류는 aiStore error 로 표시).
    if (getAiState().error === null) setKey("");
  };
  return (
    <>
      {row.keyLast4 !== null ? (
        <div className={styles.key}>
          {format("L_AI_KEY_SAVED", { last4: row.keyLast4 })}{" "}
          <button
            type="button"
            data-testid={`keyDel_${row.id}`}
            className={`${styles.sm} ${styles.danger}`}
            disabled={busy}
            onClick={() => void removeKey(row.id)}
          >
            {format("L_AI_KEY_DELETE")}
          </button>
        </div>
      ) : (
        <div className={styles.key}>
          <input
            type="password"
            data-testid={`key_${row.id}`}
            className={styles.input}
            value={key}
            placeholder={placeholder}
            aria-label={placeholder}
            autoComplete="off"
            onChange={(e) => setKey(e.target.value)}
          />
          <button type="button" className={styles.sm} disabled={busy || key === "" || bad !== null} onClick={() => void save()}>
            {format("L_SAVE")}
          </button>
        </div>
      )}
      {bad && (
        <small className={styles.err} role="alert">
          {formatError(bad)}
        </small>
      )}
      <small className={styles.sub}>{format("L_AI_KEY_STORE_HINT")}</small>
    </>
  );
}
