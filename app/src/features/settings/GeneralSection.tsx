import { useId, useRef, useState } from "react";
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

/** 설정 창 `일반` 절(F12·F14): 테마·화면 언어·AI 창 글자 크기·맞춤법 검사. 바꾸면 바로 저장한다. */
export function GeneralSection() {
  const { general, saving, error, save } = useGeneralSave();
  const id = useId();
  if (!general) return null;
  return (
    <div className={styles.section} data-testid="generalSection">
      <ul className={styles.box}>
        <Choice
          label="L_GENERAL_THEME"
          value={general.theme}
          options={[["system", "L_GENERAL_THEME_SYSTEM"], ["dark", "L_GENERAL_THEME_DARK"], ["light", "L_GENERAL_THEME_LIGHT"]]}
          busy={saving}
          onPick={(theme) => save({ theme })}
        />
        <Choice
          label="L_GENERAL_LANGUAGE"
          value={general.language}
          options={[["system", "L_LANG_SYSTEM"], ["ko", "L_LANG_KO"], ["en", "L_LANG_EN"]]}
          busy={saving}
          onPick={(language) => save({ language })}
        />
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
      </ul>
      {error && (
        <p className={styles.err} role="alert">
          {formatError(error)}
        </p>
      )}
    </div>
  );
}
