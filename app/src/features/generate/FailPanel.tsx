import { useEffect, useRef } from "react";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import type { FailedState, RetryKind } from "./useGenerateJob";
import styles from "./Generate.module.css";

/** 실행 전 거부(F5): 다시 시도해도 같으니 설정 열기만. */
const NO_RETRY_CODES = ["E_NO_PROVIDER", "E_PROVIDER_UNUSABLE"];
/** 메시지가 설정을 가리키는 실패(F6, 2026-12-09 사용자 확정): 설정 열기를 붙인다. */
const SETTINGS_CODES = [...NO_RETRY_CODES, "E_CLI_MISSING", "E_KEY", "E_KEY_READ"];

interface Props {
  state: FailedState;
  onRetry: (kind: RetryKind) => void;
  onOpenSettings: () => void;
  /** 제목·안내 문구 키(편집기 대화 칸은 수정용 키를 넘긴다). */
  title?: string;
  hint?: string;
}

/** 실패(F6 원인표·F5 예외): 메시지와 버튼. 다른 제공자·API 키 재시도는 백엔드가 준 대상·조건대로만 보인다. */
export function FailPanel({ state, onRetry, onOpenSettings, title = "L_GEN_FAIL_TITLE", hint = "I_GEN_KEPT" }: Props) {
  const { code } = state.error;
  const toSettings = SETTINGS_CODES.includes(code);
  const root = useRef<HTMLElement>(null);
  // 실패로 바뀔 때(이 묶음이 붙을 때) 한 번만 첫 버튼으로, 버튼이 없으면 묶음으로.
  useEffect(() => {
    const el = root.current;
    (el?.querySelector("button") ?? el)?.focus();
  }, []);
  return (
    <section ref={root} className={styles.panel} data-testid="fail" role="alert" tabIndex={-1}>
      <h2 className={styles.failTitle}>
        <Icon name="warning" />
        {format(title)}
      </h2>
      <p className={styles.failMsg}>{formatError(state.error)}</p>
      <p className={styles.hint}>{format(hint)}</p>
      <div className={styles.acts}>
        {!NO_RETRY_CODES.includes(code) && (
          <button type="button" className={styles.btn} onClick={() => onRetry("same")}>
            {format("L_GEN_RETRY")}
          </button>
        )}
        {state.retryOther && (
          <button type="button" className={styles.btn} onClick={() => onRetry("other")}>
            {format("L_GEN_RETRY_OTHER", { provider: state.retryOther.name })}
          </button>
        )}
        {state.retryKey && state.provider && (
          <button type="button" className={styles.btn} onClick={() => onRetry("key")}>
            {format("L_GEN_RETRY_KEY")}
          </button>
        )}
        {toSettings && (
          <button type="button" className={styles.btn} onClick={onOpenSettings}>
            {format("L_GEN_OPEN_SETTINGS")}
          </button>
        )}
      </div>
    </section>
  );
}
