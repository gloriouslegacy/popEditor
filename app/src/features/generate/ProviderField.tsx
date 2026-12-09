import type { settings } from "../../ipc";
import { format } from "../../ui/messages";
import { statusKey } from "../settings";
import styles from "./Generate.module.css";

// shortcut: messages.ko.json 을 다른 발주가 고치는 중이라 임시 문구, 카탈로그 키(L_GEN_PROVIDER_AUTO·L_GEN_PROVIDER_UNUSABLE)가 생기면 format 으로 바꾼다.
const autoLabel = (name?: string) => (name ? `자동 (${name})` : "자동");
const unusableLabel = (name: string, status: string) => `${name} (${status})`;

interface Props {
  /** settings 의 AI 개요(null = 아직 못 받음). 백엔드 값을 표시만 한다. */
  overview: settings.AiOverview | null;
  /** null = 자동. */
  value: string | null;
  /** providerError 결과(칸 아래 표시). */
  error: string | null;
  onChange: (provider: string | null) => void;
}

/** 제공자 선택(F5 입력): 자동(기본 제공자) 또는 사용 가능한 제공자 1개. 사용 불가 제공자는 상태 글자와 함께 비활성. */
export function ProviderField({ overview, value, error, onChange }: Props) {
  const main = overview?.rows.find((r) => r.id === overview.defaultProvider);
  return (
    <div className={styles.field}>
      <label className={styles.label} htmlFor="gen-provider">
        {format("L_AI_COL_PROVIDER")}
      </label>
      <select
        id="gen-provider"
        data-testid="prov"
        className={styles.input}
        value={value ?? ""}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? "gen-provider-err" : undefined}
        onChange={(e) => onChange(e.target.value || null)}
      >
        <option value="">{autoLabel(main?.displayName)}</option>
        {overview?.rows.map((r) => (
          <option key={r.id} value={r.id} disabled={r.unusableReason !== null}>
            {r.unusableReason ? unusableLabel(r.displayName, format(statusKey(r))) : r.displayName}
          </option>
        ))}
      </select>
      {error && (
        <p id="gen-provider-err" className={styles.err} role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
