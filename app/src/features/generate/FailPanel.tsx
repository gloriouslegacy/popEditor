import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import type { FailedState, RetryKind } from "./useGenerateJob";
import styles from "./Generate.module.css";

/** 실행 전 거부(F5): 다시 시도해도 같으니 설정 열기만. */
const SETTINGS_CODES = ["E_NO_PROVIDER", "E_PROVIDER_UNUSABLE"];

interface Props {
  state: FailedState;
  onRetry: (kind: RetryKind) => void;
  onOpenSettings: () => void;
}

/** 실패(F6 원인표·F5 예외): 메시지와 버튼. 다른 제공자·API 키 재시도는 백엔드가 준 대상·조건대로만 보인다. */
export function FailPanel({ state, onRetry, onOpenSettings }: Props) {
  const toSettings = SETTINGS_CODES.includes(state.error.code);
  return (
    <section className={styles.panel} data-testid="fail" role="alert">
      <h2 className={styles.failTitle}>
        <Icon name="warning" />
        {format("L_GEN_FAIL_TITLE")}
      </h2>
      <p className={styles.failMsg}>{formatError(state.error)}</p>
      <p className={styles.hint}>{format("I_GEN_KEPT")}</p>
      <div className={styles.acts}>
        {!toSettings && (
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
