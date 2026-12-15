import { useId, useRef, useState, type Ref } from "react";
import type { presets, ProjectAttachment } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { ConnChip, SkillChips, SkillPopup, skillComboProps, skillsOver, useAiOverview, useSkills, useSkillTrigger, type ConnValue } from "../settings";
import { attachmentKeys, Attachments, type Attachment } from "./Attachments";
import { canSubmit, connRequest, COUNTS, DEFAULT_COUNT, promptError, providerError, toInput, type GenerateInput } from "./generateDraft";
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
  /** 연결 오류 옆 설정 열기(F5)·칩 팝업 `모델 관리…`. */
  onOpenSettings?: () => void;
  /** 스킬 합계 초과 안내 옆 설정 열기(설정 창 스킬 절, F15). */
  onOpenSkills?: () => void;
  /** 작업 중이면 칩을 끄고 열린 팝업을 닫는다. */
  busy?: boolean;
  /** 마지막 작업이 결과로 끝남 — 스킬 칩을 비운다(실패·취소면 남김, F15). */
  done?: boolean;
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

type PromptProps = {
  value: string;
  onChange: (prompt: string) => void;
  /** 고른 스킬 칩 이름(고른 순, F15). */
  chips: string[];
  onChips: (update: (chips: string[]) => string[]) => void;
  /** 스킬 합계 초과·쓸 수 없는 칩(formatError 를 거친 값). */
  skillErr: string | null;
  onOpenSkills: () => void;
};

/** 프롬프트(필수)와 맨 앞 `/`·`$` 스킬 칩(F15). 처음 열었을 때 빈 칸에 오류를 띄우지 않고, 한 번 입력하거나 떠나면 바로 보인다. */
function PromptField({ value, onChange, chips, onChips, skillErr, onOpenSkills }: PromptProps) {
  const [touched, setTouched] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  // 수정 화면 입력칸(F8)과 목록 id 가 겹치지 않게.
  const listId = useId();
  const trigger = useSkillTrigger("generate", chips, (name, rest) => {
    onChips((c) => [...c, name]);
    onChange(rest);
  });
  const err = touched ? promptError(value) : null;
  const removeChip = (name: string) => {
    onChips((c) => c.filter((n) => n !== name));
    field.current?.focus();
  };
  return (
    <div className={`${styles.field} ${styles.grow}`}>
      <label className={styles.label} htmlFor="gen-prompt">
        {format("L_FIELD_PROMPT")}
      </label>
      <SkillChips names={chips} onRemove={removeChip} />
      <textarea
        ref={field}
        id="gen-prompt"
        data-testid="prompt"
        className={`${styles.input} ${styles.prompt}`}
        value={value}
        {...skillComboProps(trigger, listId)}
        aria-invalid={err ? true : undefined}
        aria-describedby={err ? "gen-prompt-err gen-prompt-hint" : "gen-prompt-hint"}
        onChange={(e) => {
          onChange(e.target.value);
          setTouched(true);
          trigger.scan(e.target);
        }}
        onSelect={(e) => trigger.scan(e.currentTarget)}
        onKeyDown={trigger.onKeyDown}
        onBlur={() => {
          setTouched(true);
          trigger.close();
        }}
      />
      <SkillPopup trigger={trigger} id={listId} />
      <small id="gen-prompt-hint" className={styles.hint}>
        {format("L_SKILL_PICK_HINT")}
      </small>
      {err && (
        <p id="gen-prompt-err" className={styles.err} role="alert">
          {err}
        </p>
      )}
      {skillErr && (
        <div className={styles.skillOver} role="alert">
          <p className={styles.err}>{skillErr}</p>
          <button type="button" className={styles.btn} onClick={onOpenSkills}>
            {format("L_SKILL_OPEN_SETTINGS")}
          </button>
        </div>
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

const AUTO: ConnValue = { pick: "auto", model: null, effort: null };

/** 스킬 칩(F15): 마지막 작업이 결과로 끝나면 비우고(실패·취소면 남김), 보낼 수 없으면 skillErr. */
function useChips(done: boolean) {
  const [chips, setChips] = useState<string[]>([]);
  const [wasDone, setWasDone] = useState(done);
  if (done !== wasDone) {
    setWasDone(done);
    if (done) setChips([]);
  }
  const { rows } = useSkills();
  return { chips, setChips, skillErr: skillsOver(rows ?? [], "generate", chips) };
}

/** 왼쪽 요청 폼(F5 입력): 프리셋·프롬프트·첨부·시안 수와 늘 보이는 아래 연결 칩·만들기 버튼. */
export function GenerateForm({ title, presetList, presetError, onPresetChange, onSubmit, onOpenSettings, onOpenSkills, busy, done = false, goRef }: Props) {
  const [picked, setPicked] = useState<string | null>(null);
  const [prompt, setPrompt] = useState("");
  const { chips, setChips, skillErr } = useChips(done);
  const [count, setCount] = useState(DEFAULT_COUNT);
  const [files, setFiles] = useState<Attachment[]>([]);
  // 첨부를 가져오는 중이면 만들기를 막는다(그 파일이 빠진 채 보내지 않게).
  const [attaching, setAttaching] = useState(false);
  // 이번 요청의 연결·모델·강도(설정에 저장 안 함). 처음은 자동, 칩이 개요에 맞춰 다시 계산한다.
  const [conn, setConn] = useState<ConnValue | null>(AUTO);
  const { overview } = useAiOverview();
  const { provider, choice } = connRequest(overview, conn);

  // 고른 프리셋이 목록에 없으면(처음·삭제됨) 첫 항목.
  const presetId = presetList?.find((p) => p.id === picked)?.id ?? presetList?.[0]?.id ?? null;
  const draft = { presetId, prompt, count, attachments: attachmentKeys(files), provider };
  const providerErr = providerError(overview, provider);
  // E_NO_PROVIDER 면 칩 글자가 이미 그 문구라 줄을 따로 두지 않는다(같은 문구 두 번 방지).
  const connAlert = providerErr === formatError({ code: "E_NO_PROVIDER" }) ? null : providerErr;
  const ready = canSubmit(draft) && !attaching && !providerErr && !skillErr;

  const submit = () => {
    const attached = files.flatMap(({ key, name, mime, w, h }) => (key ? [{ key, name, mime, w, h }] : []));
    const skills = chips.length > 0 && { skills: chips };
    if (presetId !== null && ready) onSubmit({ ...toInput({ ...draft, presetId }), ...(choice && { choice }), ...skills }, attached);
  };
  const openSettings = () => onOpenSettings?.();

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
        <PromptField
          value={prompt}
          onChange={setPrompt}
          chips={chips}
          onChips={setChips}
          skillErr={skillErr && formatError(skillErr)}
          onOpenSkills={() => onOpenSkills?.()}
        />
        <Attachments files={files} onChange={setFiles} onBusy={setAttaching} />
        <CountField value={count} onChange={setCount} />
      </div>
      <div className={styles.goBar}>
        <ConnChip value={conn} onChange={setConn} lastProvider={null} onManage={openSettings} disabled={busy} />
        {providerErr && (
          <button type="button" className={styles.btn} onClick={openSettings}>
            {format("L_GEN_OPEN_SETTINGS")}
          </button>
        )}
        <button ref={goRef} type="submit" className={styles.primary} data-testid="go" disabled={!ready}>
          {format("L_GEN_SUBMIT")}
        </button>
        {connAlert && (
          <p className={styles.err} role="alert">
            {connAlert}
          </p>
        )}
        <small className={styles.hint}>{format("I_GEN_DURATION")}</small>
      </div>
    </form>
  );
}
