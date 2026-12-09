import { useState, type Ref } from "react";
import type { jobs, presets, ProjectAttachment } from "../../ipc";
import { format } from "../../ui/messages";
import { useAiOverview } from "../settings";
import { attachmentKeys, Attachments, type Attachment } from "./Attachments";
import { canSubmit, COUNTS, DEFAULT_COUNT, promptError, providerError, toInput, type GenerateInput } from "./generateDraft";
import { ModelEffortField } from "./ModelEffortField";
import { ProviderField } from "./ProviderField";
import styles from "./Generate.module.css";

interface Props {
  title: string;
  /** null = 아직 못 읽음. */
  presetList: presets.PresetSummary[] | null;
  /** 프리셋 목록을 읽지 못했을 때의 문구(formatError 를 거친 값). */
  presetError: string | null;
  /** 사용자가 프리셋 칸에서 고른 id(목록에 없을 때 첫 항목으로 돌리는 규칙은 부르는 쪽도 같다). */
  onPresetChange?: (presetId: string) => void;
  /** `attached` = 보낸 첨부 키의 원래 파일 정보(같은 순서, 결과 카드 선택 때 projects.create 로 보냄). */
  onSubmit: (input: GenerateInput, attached: ProjectAttachment[]) => void;
  /** 제공자 칸 오류 옆 설정 열기(F5). */
  onOpenSettings?: () => void;
  /** '시안 만들기' 버튼(진행이 끝나면 부르는 쪽이 포커스를 돌린다). */
  goRef?: Ref<HTMLButtonElement>;
}

type PresetProps = Pick<Props, "presetList" | "presetError"> & { value: string | null; onChange: (id: string) => void };

/** 프리셋 선택(필수). 목록이 비었거나 못 읽으면 막고 칸 아래에 안내·오류. */
function PresetField({ presetList, presetError, value, onChange }: PresetProps) {
  const note = presetError ?? (presetList?.length === 0 ? format("I_PRESET_EMPTY") : null);
  return (
    <div className={styles.field}>
      <label className={styles.label} htmlFor="gen-preset">
        {format("L_FIELD_PRESET")}
      </label>
      <select
        id="gen-preset"
        data-testid="preset"
        className={styles.input}
        value={value ?? ""}
        disabled={!presetList?.length}
        aria-describedby={note ? "gen-preset-note" : undefined}
        onChange={(e) => onChange(e.target.value)}
      >
        {presetList?.map((p) => (
          <option key={p.id} value={p.id}>
            {format("L_GEN_PRESET_OPTION", { name: p.name, w: p.w, h: p.h })}
          </option>
        ))}
      </select>
      {note && (
        <p id="gen-preset-note" className={presetError ? styles.err : styles.hint} role={presetError ? "alert" : undefined}>
          {note}
        </p>
      )}
    </div>
  );
}

/** 프롬프트(필수). 처음 열었을 때 빈 칸에 오류를 띄우지 않고, 한 번 입력하거나 떠나면 바로 보인다. */
function PromptField({ value, onChange }: { value: string; onChange: (prompt: string) => void }) {
  const [touched, setTouched] = useState(false);
  const err = touched ? promptError(value) : null;
  return (
    <div className={`${styles.field} ${styles.grow}`}>
      <label className={styles.label} htmlFor="gen-prompt">
        {format("L_FIELD_PROMPT")}
      </label>
      <textarea
        id="gen-prompt"
        data-testid="prompt"
        className={`${styles.input} ${styles.prompt}`}
        value={value}
        aria-invalid={err ? true : undefined}
        aria-describedby={err ? "gen-prompt-err" : undefined}
        onChange={(e) => {
          onChange(e.target.value);
          setTouched(true);
        }}
        onBlur={() => setTouched(true)}
      />
      {err && (
        <p id="gen-prompt-err" className={styles.err} role="alert">
          {err}
        </p>
      )}
    </div>
  );
}

/** 시안 수 1~4 버튼 묶음. */
function CountField({ value, onChange }: { value: number; onChange: (count: number) => void }) {
  return (
    <div className={styles.field}>
      <span className={styles.label} id="gen-count-label">
        {format("L_FIELD_COUNT")}
      </span>
      <div className={styles.count} role="group" aria-labelledby="gen-count-label" data-testid="count">
        {COUNTS.map((n) => (
          <button key={n} type="button" aria-pressed={n === value} onClick={() => onChange(n)}>
            {n}
          </button>
        ))}
      </div>
    </div>
  );
}

/** 왼쪽 요청 폼(F5 입력): 프리셋·프롬프트·첨부·시안 수·제공자·모델·강도와 늘 보이는 아래 만들기 버튼. */
export function GenerateForm({ title, presetList, presetError, onPresetChange, onSubmit, onOpenSettings, goRef }: Props) {
  const [picked, setPicked] = useState<string | null>(null);
  const [prompt, setPrompt] = useState("");
  const [count, setCount] = useState(DEFAULT_COUNT);
  const [files, setFiles] = useState<Attachment[]>([]);
  // 첨부를 가져오는 중이면 만들기를 막는다(그 파일이 빠진 채 보내지 않게).
  const [attaching, setAttaching] = useState(false);
  // null = 자동. 고른 제공자가 나중에 사용 불가가 돼도 자동으로 바꾸지 않는다(F5).
  const [provider, setProvider] = useState<string | null>(null);
  const { overview } = useAiOverview();
  // 이번 요청만의 모델·강도(설정에 저장 안 함). 제공자를 바꾸거나 자동 대상이 바뀌면 버린다(F5).
  const [choice, setChoice] = useState<jobs.GenerateChoice | null>(null);
  const pending = !overview || overview.badge === "checking";
  const targetId = provider ?? overview?.defaultProvider ?? null;
  if (choice && choice.provider !== targetId) setChoice(null);

  // 고른 프리셋이 목록에 없으면(처음·삭제됨) 첫 항목.
  const presetId = presetList?.find((p) => p.id === picked)?.id ?? presetList?.[0]?.id ?? null;
  const draft = { presetId, prompt, count, attachments: attachmentKeys(files), provider };
  const providerErr = providerError(overview, provider);
  const ready = canSubmit(draft) && !attaching && !providerErr;

  const submit = () => {
    const attached = files.flatMap(({ key, name, mime, w, h }) => (key ? [{ key, name, mime, w, h }] : []));
    if (presetId !== null && ready) onSubmit({ ...toInput({ ...draft, presetId }), ...(choice && { choice }) }, attached);
  };

  return (
    <form
      className={styles.ask}
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <div className={styles.form}>
        <h1>{title}</h1>
        <PresetField
          presetList={presetList}
          presetError={presetError}
          value={presetId}
          onChange={(id) => {
            setPicked(id);
            onPresetChange?.(id);
          }}
        />
        <PromptField value={prompt} onChange={setPrompt} />
        <Attachments files={files} onChange={setFiles} onBusy={setAttaching} />
        <CountField value={count} onChange={setCount} />
        <ProviderField
          overview={overview}
          value={provider}
          error={providerErr}
          onChange={(p) => {
            setProvider(p);
            setChoice(null);
          }}
          onOpenSettings={onOpenSettings}
        />
        <ModelEffortField
          row={overview?.rows.find((r) => r.id === targetId) ?? null}
          pending={pending}
          value={choice}
          onChange={setChoice}
        />
      </div>
      <div className={styles.goBar}>
        <button ref={goRef} type="submit" className={styles.primary} data-testid="go" disabled={!ready}>
          {format("L_GEN_SUBMIT")}
        </button>
        <small className={styles.hint}>{format("I_GEN_DURATION")}</small>
      </div>
    </form>
  );
}
