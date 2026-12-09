import type { jobs, settings } from "../../ipc";
import { format } from "../../ui/messages";
import styles from "./Generate.module.css";

const NONE: settings.ModelChoice = { model: null, effort: null, models: [], efforts: [] };

interface Props {
  /** 실행할 제공자 행(직접 고른 것, 자동이면 기본 제공자). null = 첫 확인 전이거나 기본 제공자 없음. */
  row: settings.ProviderRowDto | null;
  /** 첫 상태 확인 전(두 칸을 끈다). */
  pending: boolean;
  /** 이번 요청만 바꾼 값(row 제공자의 것만). null = 설정값 그대로. */
  value: jobs.GenerateChoice | null;
  onChange: (choice: jobs.GenerateChoice) => void;
}

/** 모델·추론 강도(F5 입력): 실행할 제공자의 설정값을 보이고 이번 요청만 바꾼다(설정에 저장하지 않음). 강도 미지원은 칸을 끄고 "지원 안 함". */
export function ModelEffortField({ row, pending, value, onChange }: Props) {
  const choice = row?.choice ?? NONE;
  const { model, effort } = value ?? choice;
  const off = pending || !row;
  const waiting = pending && !row;
  const change = (m: string | null, e: settings.Effort | null) => row && onChange({ provider: row.id, model: m, effort: e });
  return (
    <div className={styles.pair}>
      <div className={styles.field}>
        <label className={styles.label} htmlFor="gen-model">
          {format("L_AI_MODEL")}
        </label>
        <select id="gen-model" data-testid="model" className={styles.input} value={model ?? ""} disabled={off} onChange={(e) => change(e.target.value || null, effort)}>
          <option value="">{format(waiting ? "L_AI_LOGIN_CHECKING" : "L_AI_MODEL_DEFAULT")}</option>
          {choice.models.map((m) => (
            <option key={m}>{m}</option>
          ))}
        </select>
      </div>
      <div className={styles.field}>
        <label className={styles.label} htmlFor="gen-effort">
          {format("L_AI_EFFORT")}
        </label>
        <select
          id="gen-effort"
          data-testid="effort"
          className={styles.input}
          value={effort ?? ""}
          disabled={off || choice.efforts.length === 0}
          onChange={(e) => change(model, e.target.value as settings.Effort)}
        >
          {choice.efforts.length === 0 && <option value="">{format(waiting ? "L_AI_LOGIN_CHECKING" : "L_AI_EFFORT_UNSUPPORTED")}</option>}
          {choice.efforts.map((v) => (
            <option key={v} value={v}>
              {format(`L_AI_EFFORT_${v.toUpperCase()}`)}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}
