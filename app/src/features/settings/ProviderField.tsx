import type { settings } from "../../ipc";
import { format } from "../../ui/messages";
import styles from "./Fields.module.css";

const UNUSABLE: Record<NonNullable<settings.ProviderRowDto["unusableReason"]>, string> = {
  notInstalled: "L_AI_STATUS_NOT_INSTALLED",
  checkFailed: "L_AI_STATUS_CHECK_FAILED",
  expired: "L_AI_STATUS_EXPIRED",
  loggedOut: "L_AI_STATUS_LOGGED_OUT",
  freePlan: "L_AI_STATUS_FREE_PLAN",
};

const autoLabel = (name?: string) => (name ? format("L_GEN_PROVIDER_AUTO_NAMED", { provider: name }) : format("L_GEN_PROVIDER_AUTO"));
const unusableLabel = (name: string, status: string) => format("L_GEN_PROVIDER_UNUSABLE", { provider: name, status });

interface Props {
  /** settings 의 AI 개요(null = 아직 못 받음). 백엔드 값을 표시만 한다. */
  overview: settings.AiOverview | null;
  /** null = 자동. */
  value: string | null;
  /** providerError 결과(칸 아래 표시). E_NO_PROVIDER·E_PROVIDER_UNUSABLE 뿐이라 늘 설정 열기를 함께 보인다(F5). */
  error: string | null;
  onChange: (provider: string | null) => void;
  /** 설정 화면으로(FailPanel 의 설정 열기와 같은 동작). 없으면 버튼을 그리지 않는다. */
  onOpenSettings?: () => void;
  /** false 면 "자동" 항목을 그리지 않는다(편집기 F7 대화 칸). 기본 true. */
  allowAuto?: boolean;
}

/** 제공자 선택(F5 입력): 자동(기본 제공자) 또는 사용 가능한 제공자 1개. 사용 불가 제공자는 상태 글자와 함께 비활성. */
export function ProviderField({ overview, value, error, onChange, onOpenSettings, allowAuto = true }: Props) {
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
        {allowAuto && <option value="">{autoLabel(main?.displayName)}</option>}
        {overview?.rows.map((r) => (
          <option key={r.id} value={r.id} disabled={r.unusableReason !== null}>
            {r.unusableReason ? unusableLabel(r.displayName, format(UNUSABLE[r.unusableReason])) : r.displayName}
          </option>
        ))}
      </select>
      {error && (
        <div className={styles.errRow}>
          <p id="gen-provider-err" className={styles.err} role="alert">
            {error}
          </p>
          {onOpenSettings && (
            <button type="button" className={styles.btn} onClick={onOpenSettings}>
              {format("L_GEN_OPEN_SETTINGS")}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
