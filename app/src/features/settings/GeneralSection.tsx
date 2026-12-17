import { useId, useRef, useState, type ReactNode } from "react";
import { asAppError, type AppError, type settings } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { setGeneral, useGeneral } from "./generalStore";
import styles from "./Sections.module.css";

type General = settings.General;

/**
 * 일반 항목 바로 저장. 저장하는 동안 바꾼 값을 먼저 보이고, 실패하면 저장된 값으로 돌아가 오류를 낸다.
 * 칸마다 General 전체를 보내므로 저장 중에는 모든 칸을 막는다(겹친 저장이 앞 값을 덮지 않게).
 */
export function useGeneralSave() {
  const general = useGeneral();
  const [pending, setPending] = useState<General | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const busy = useRef(false);
  const save = (change: Partial<General>) => {
    if (busy.current || !general) return;
    busy.current = true;
    const next = { ...general, ...change };
    setPending(next);
    setError(null);
    setGeneral(next)
      .catch((e: unknown) => setError(asAppError(e, "settings_set_general", "settings")))
      .finally(() => {
        busy.current = false;
        setPending(null);
      });
  };
  return { general: pending ?? general, saving: pending !== null, error, save };
}

/** 저장 중에도 포커스를 잃지 않게 disabled 대신 aria-disabled 로 막는다(겹친 저장은 save 가 무시). */
export function Switch({ on, labelledBy, describedBy, busy, onToggle }: { on: boolean; labelledBy: string; describedBy?: string; busy: boolean; onToggle: () => void }) {
  return (
    <button
      type="button"
      role="switch"
      className={styles.sw}
      aria-checked={on}
      aria-labelledby={labelledBy}
      aria-describedby={describedBy}
      aria-disabled={busy}
      onClick={onToggle}
    />
  );
}

/** 일반·정보 절의 묶음: 제목 + 테두리 상자 하나(F21 목업). */
export function Group({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className={styles.group} aria-labelledby={id}>
      <h4 id={id}>{format(title)}</h4>
      <ul className={styles.box}>{children}</ul>
    </section>
  );
}

type ChoiceProps<V extends string> = { label: string; value: V; options: [V, string][]; busy: boolean; onPick: (v: V) => void };

function Choice<V extends string>({ label, value, options, busy, onPick }: ChoiceProps<V>) {
  const id = useId();
  return (
    <li>
      <span id={id}>{format(label)}</span>
      <div className={styles.seg} role="radiogroup" aria-labelledby={id}>
        {options.map(([v, key]) => (
          <label key={v}>
            <input type="radio" name={id} checked={v === value} aria-disabled={busy} onChange={() => onPick(v)} />
            <span>{format(key)}</span>
          </label>
        ))}
      </div>
    </li>
  );
}

const LANGUAGES: [General["language"], string][] = [["system", "L_LANG_SYSTEM"], ["ko", "L_LANG_KO"], ["en", "L_LANG_EN"]];

/** 설정 창 `일반` 절(F12·F14·F21): 모양(테마·화면 언어) · AI 대화(글자 크기·맞춤법 검사). 바꾸면 바로 저장한다. */
export function GeneralSection() {
  const { general, saving, error, save } = useGeneralSave();
  const id = useId();
  if (!general) return null;
  return (
    <div className={styles.section} data-testid="generalSection">
      <Group title="L_GENERAL_GROUP_LOOK">
        <Choice
          label="L_GENERAL_THEME"
          value={general.theme}
          options={[["system", "L_GENERAL_THEME_SYSTEM"], ["light", "L_GENERAL_THEME_LIGHT"], ["dark", "L_GENERAL_THEME_DARK"]]}
          busy={saving}
          onPick={(theme) => save({ theme })}
        />
        <li>
          <label htmlFor={`${id}l`}>{format("L_GENERAL_LANGUAGE")}</label>
          <select
            id={`${id}l`}
            className={styles.select}
            value={general.language}
            aria-disabled={saving}
            onChange={(e) => save({ language: e.target.value as General["language"] })}
          >
            {LANGUAGES.map(([v, key]) => (
              <option key={v} value={v}>
                {format(key)}
              </option>
            ))}
          </select>
        </li>
      </Group>
      <Group title="L_GENERAL_GROUP_CHAT">
        <Choice
          label="L_GENERAL_CHAT_FONT"
          value={general.chatFont}
          options={[["small", "L_GENERAL_CHAT_FONT_SMALL"], ["medium", "L_GENERAL_CHAT_FONT_MEDIUM"], ["large", "L_GENERAL_CHAT_FONT_LARGE"]]}
          busy={saving}
          onPick={(chatFont) => save({ chatFont })}
        />
        <li>
          <span id={id}>{format("L_GENERAL_SPELLCHECK")}</span>
          <Switch on={general.spellcheck} labelledBy={id} busy={saving} onToggle={() => save({ spellcheck: !general.spellcheck })} />
        </li>
      </Group>
      {error && (
        <p className={styles.err} role="alert">
          {formatError(error)}
        </p>
      )}
    </div>
  );
}
