import { useState } from "react";
import type { AppError } from "../../ipc";
import { format } from "../../ui/messages";
import { logout, unlockKeys } from "./aiStore";
import { connName } from "./connText";
import { actName, takeError, type CardProps } from "./cardKit";
import { cancel, start, useLogin } from "./loginStore";
import { ModelPick } from "./ModelPick";
import { cardText } from "./SubCard";
import styles from "./SubCard.module.css";
import { ProviderLogo } from "./usage/ProviderLogo";

/**
 * OpenRouter 무료 연결 한 줄(F12): 브라우저 로그인(PKCE)으로 키를 받아 키링에 두고, `연결 해제` 는 그 키링 항목 삭제.
 * 키 원문·끝 4자리는 보이지 않고 상태만. 키링이 잠겼거나 다른 연결이 로그인 중이면 조작을 막고, 자기 키가 잠겼으면 `잠금 풀기` 만(KeyCard 와 같음).
 */
export function FreeCard({ conn, busy, locked, listFailed }: CardProps) {
  const login = useLogin();
  const [local, setLocal] = useState<AppError | null>(null);
  const name = connName("openrouter");
  const active = login.conn === "openrouter";
  const linked = conn.direct;
  const error = login.failed?.conn === "openrouter" ? login.failed.error : local;
  const off = busy || locked || login.conn !== null;
  const [stateKey, lamp] = conn.keyLocked
    ? ["L_AI_KEY_LOCKED", "gray"]
    : active
      ? ["L_SUB_LOGGING_IN", "blue"]
      : linked
        ? ["L_SUB_CONNECTED", "green"]
        : [null, "gray"];
  const disconnect = async () => {
    setLocal(null);
    if (!(await logout("openrouter"))) setLocal(takeError());
  };
  const connect = () => {
    setLocal(null);
    void start("openrouter", false);
  };
  const unlock = async () => {
    setLocal(null);
    await unlockKeys();
    setLocal(takeError());
  };
  const btn = { type: "button", className: styles.btn } as const;
  return (
    <li className={styles.card} data-testid="freeCard">
      <ProviderLogo provider="openrouter" />
      <div className={styles.name}>
        <b>{name}</b>
        <small>{format("L_CONN_TAG_FREE_MODELS")}</small>
      </div>
      <span className={`${styles.st} ${styles[lamp]}`} data-testid="freeState" aria-live="polite">
        {stateKey && <i className={styles.dot} aria-hidden="true" />}
        {stateKey && format(stateKey)}
      </span>
      {active ? (
        <button {...btn} aria-label={actName(name, "L_SUB_LOGIN_CANCEL")} disabled={login.step === "starting"} onClick={() => void cancel()}>
          {format("L_SUB_LOGIN_CANCEL")}
        </button>
      ) : conn.keyLocked ? (
        <button {...btn} data-testid="unlock_openrouter" aria-label={actName(name, "L_AI_KEY_UNLOCK")} disabled={busy} onClick={() => void unlock()}>
          {format("L_AI_KEY_UNLOCK")}
        </button>
      ) : linked ? (
        <button {...btn} aria-label={actName(name, "L_AI_OR_DISCONNECT")} disabled={off} onClick={() => void disconnect()}>
          {format("L_AI_OR_DISCONNECT")}
        </button>
      ) : (
        <button {...btn} disabled={off} onClick={connect}>
          {format("L_AI_OR_CONNECT")}
        </button>
      )}
      <span />
      {active && <p className={`${styles.more} ${styles.panel}`}>{format("L_SUB_LOGIN_WAIT")}</p>}
      {linked && !active && <ModelPick conn={conn} busy={busy} listFailed={listFailed} />}
      {error && (
        <p className={`${styles.more} ${styles.err}`} role="alert">
          {cardText(error)}
        </p>
      )}
    </li>
  );
}
