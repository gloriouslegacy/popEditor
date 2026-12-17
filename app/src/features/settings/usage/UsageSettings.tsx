import { useId, useState } from "react";
import type { AppError, settings } from "../../../ipc";
import { format, formatError } from "../../../ui/messages";
import { ProviderLogo } from "./ProviderLogo";
import { setUsage, useUsage } from "./usageStore";
import shared from "../Settings.module.css";
import styles from "./UsageSettings.module.css";

type Prefs = settings.UsagePrefs;
type Provider = settings.UsageProvider;

const PROVIDERS: readonly Provider[] = ["claude", "codex", "agy", "openrouter"];

/** 저장 중에도 포커스를 잃지 않게 disabled 대신 aria-disabled 로 막는다(겹친 저장은 setUsage 가 무시). */
function Switch({ on, labelledBy, describedBy, busy, onToggle }: { on: boolean; labelledBy: string; describedBy?: string; busy: boolean; onToggle: () => void }) {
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
      <div className={styles.seg} role="group" aria-labelledby={id}>
        {options.map(([v, key]) => (
          <button key={v} type="button" aria-pressed={v === value} aria-disabled={busy} onClick={() => onPick(v)}>
            {format(key)}
          </button>
        ))}
      </div>
    </li>
  );
}

/** 설정 AI 절 `사용량` 묶음(F13). 바꾸면 바로 저장하고, 실패하면 저장소가 저장된 값으로 되돌린 화면에 E_SAVE 등을 보인다. */
export function UsageSettings() {
  const { prefs, saving } = useUsage();
  const [error, setError] = useState<AppError | null>(null);
  const id = useId();
  if (!prefs) return null;
  const save = (change: Partial<Prefs>) => {
    if (saving) return;
    setError(null);
    void setUsage({ ...prefs, ...change }).then(setError);
  };
  const toggleConn = (p: Provider) => {
    const hidden = prefs.usageHidden;
    save({ usageHidden: hidden.includes(p) ? hidden.filter((h) => h !== p) : [...hidden, p] });
  };
  return (
    <section className={styles.usage} aria-labelledby={`${id}t`} data-testid="usagePrefs">
      <h3 id={`${id}t`} tabIndex={-1} data-focus="usage">
        {format("L_AI_USAGE_PREFS")}
      </h3>
      <ul>
        <li>
          <div>
            <span id={`${id}s`}>{format("L_AI_USAGE_SUB")}</span>
            <small id={`${id}d`} className={shared.sub}>
              {format("L_AI_USAGE_SUB_HINT")}
            </small>
          </div>
          <Switch on={prefs.subUsage} labelledBy={`${id}s`} describedBy={`${id}d`} busy={saving} onToggle={() => save({ subUsage: !prefs.subUsage })} />
        </li>
        <Choice
          label="L_AI_USAGE_DISPLAY"
          value={prefs.usageDisplay}
          options={[["used", "L_AI_USAGE_DISPLAY_USED"], ["remaining", "L_AI_USAGE_DISPLAY_REMAINING"]]}
          busy={saving}
          onPick={(usageDisplay) => save({ usageDisplay })}
        />
        <Choice
          label="L_AI_USAGE_FORMAT"
          value={prefs.usageFormat}
          options={[["compact", "L_AI_USAGE_FORMAT_COMPACT"], ["verbose", "L_AI_USAGE_FORMAT_VERBOSE"]]}
          busy={saving}
          onPick={(usageFormat) => save({ usageFormat })}
        />
        <li>
          <span id={`${id}c`}>{format("L_AI_USAGE_SHOWN")}</span>
          <div className={styles.conns} role="group" aria-labelledby={`${id}c`}>
            {PROVIDERS.map((p) => (
              <span key={p}>
                <ProviderLogo provider={p} />
                <span id={`${id}${p}`}>{format(`L_CONN_${p.toUpperCase()}`)}</span>
                <Switch on={!prefs.usageHidden.includes(p)} labelledBy={`${id}c ${id}${p}`} busy={saving} onToggle={() => toggleConn(p)} />
              </span>
            ))}
          </div>
        </li>
      </ul>
      {error && (
        <p className={shared.err} role="alert">
          {formatError(error)}
        </p>
      )}
    </section>
  );
}
