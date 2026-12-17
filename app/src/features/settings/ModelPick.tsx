import { useId, useState } from "react";
import type { AppError, settings } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { setModel } from "./aiStore";
import { connName, effortKey, modelLabel, modelShort } from "./connText";
import { actName, takeError, type CardProps } from "./cardKit";
import { effortsFor, fitEffort } from "./modelRules";
import styles from "./SubCard.module.css";

/**
 * 연결별 모델·추론 강도(F2·F12). CLI 연결은 맨 위 `CLI 기본값`(= null, 모델 인자 없음, 목록을 읽은 agy 는 없음) + 목록(표시 이름),
 * HTTP 연결의 null 은 첫 모델로 실행되므로 그 모델로 보인다. 강도 선택지는 그 모델이 지원하는 것, 모델을 바꾸면 맞춘 강도를 함께 저장(F18). 바로 저장, 실패하면 aiStore 가 되돌리고 오류는 이 칸 아래.
 */
export function ModelPick({ conn, busy, listFailed }: Omit<CardProps, "locked">) {
  const [failed, setFailed] = useState<AppError | null>(null);
  const errId = `${useId()}-err`;
  const name = connName(conn.id);
  const cli = conn.transport === "cli";
  const { model, cliDefault, effort, models } = conn.choice;
  const efforts = effortsFor(conn.choice, cli ? model : (model ?? models[0] ?? null));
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
          <select
            {...common}
            data-testid={`model_${conn.id}`}
            aria-label={actName(name, "L_AI_MODEL")}
            value={cli ? (model ?? "") : modelLabel(conn)}
            disabled={busy}
            onChange={(e) => {
              const m = e.target.value || null;
              void save(m, fitEffort(effortsFor(conn.choice, m), effort));
            }}
          >
            {cli && cliDefault && <option value="">{format("L_AI_MODEL_DEFAULT")}</option>}
            {models.map((m) => (
              <option key={m} value={m}>
                {modelShort(conn, m)}
              </option>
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
                {format(effortKey(v))}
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
