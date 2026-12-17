import { useId, useState } from "react";
import type { AppError, settings } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { setDefault } from "./aiStore";
import { takeError } from "./cardKit";
import { effortKey, fullName, modelShort, statusKey } from "./connText";
import styles from "./Settings.module.css";
import cards from "./SubCard.module.css";

type Group = settings.ConnRow["group"];
const GROUPS: [Group, string][] = [
  ["sub", "L_CONN_TAG_SUB"],
  ["key", "L_CONN_TAG_KEY"],
  ["free", "L_CONN_TAG_FREE"],
];
const NOTE: Partial<Record<Group, string>> = { key: "L_CONN_NOTE_KEY", free: "L_CONN_NOTE_FREE" };

/** 못 쓰는 연결은 상태 글자를 붙인다(F22 — 고른 값이 못 써도 다른 연결로 바꾸지 않고 그대로 보인다). */
const label = (c: settings.ConnRow) =>
  c.direct ? fullName(c.id) : format("L_CONN_WITH_STATE", { name: fullName(c.id), status: format(statusKey(c)) });

function detail({ choice }: settings.ConnRow, model: string): string {
  if (!choice.effort) return format("L_AI_DEFAULT_MODEL", { model });
  return format("L_AI_DEFAULT_DETAIL", { model, effort: format(effortKey(choice.effort)) });
}

/**
 * 설정 AI 절 맨 위 `기본 AI`(F22): 쓸 수 있는 연결 + 지금 고른 값만 고를 수 있다. 바로 저장(`settings.setDefault`),
 * 실패하면 aiStore 가 되돌리고 오류는 이 칸 아래. API 키·OpenRouter 를 고르면 요금·한도 안내 한 줄.
 */
export function DefaultAiPick({ overview, busy }: { overview: settings.AiOverview; busy: boolean }) {
  const [failed, setFailed] = useState<AppError | null>(null);
  const id = useId();
  const def = overview.conns.find((c) => c.id === overview.default);
  const note = def && NOTE[def.group];
  const save = async (v: settings.ConnId) => {
    setFailed(null);
    if (!(await setDefault(v))) setFailed(takeError());
  };
  return (
    <section aria-labelledby={`${id}-title`}>
      <ul className={cards.box}>
        <li className={`${cards.card} ${cards.def}`} data-testid="defaultAi">
          <div>
            <label id={`${id}-title`} htmlFor={id}>
              <b>{format("L_AI_DEFAULT")}</b>
            </label>
            <small className={styles.sub}>{format("I_AI_DEFAULT_DESC")}</small>
          </div>
          <div>
            <select
              id={id}
              className={def ? cards.input : `${cards.input} ${cards.need}`}
              aria-describedby={`${id}-more`}
              value={def?.id ?? ""}
              disabled={busy}
              onChange={(e) => void save(e.target.value as settings.ConnId)}
            >
              {!def && (
                <option value="" disabled>
                  {format("L_AI_DEFAULT_PH")}
                </option>
              )}
              {GROUPS.map(([group, key]) => {
                const conns = overview.conns.filter((c) => c.group === group && (c.direct || c === def));
                return (
                  conns.length > 0 && (
                    <optgroup key={group} label={format(key)}>
                      {conns.map((c) => (
                        <option key={c.id} value={c.id}>
                          {label(c)}
                        </option>
                      ))}
                    </optgroup>
                  )
                );
              })}
            </select>
            <div id={`${id}-more`}>
              {def && <small className={styles.sub}>{detail(def, modelShort(def))}</small>}
              {note && <small className={styles.sub}>{format(note)}</small>}
              {!def && (
                <small className={`${styles.sub} ${cards.warn}`} role="status">
                  <Icon name="warning" />
                  <span>
                    <b>{format("L_AI_NO_DEFAULT")}</b> {format("I_AI_DEFAULT_OFF")}
                  </span>
                </small>
              )}
              {failed && (
                <p className={cards.err} role="alert">
                  {formatError(failed)}
                </p>
              )}
            </div>
          </div>
        </li>
      </ul>
    </section>
  );
}
