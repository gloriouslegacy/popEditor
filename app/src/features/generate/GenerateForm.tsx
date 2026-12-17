import { useRef, useState, type ReactNode, type Ref, type RefObject } from "react";
import { limits as L } from "../../domain";
import type { presets, ProjectAttachment } from "../../ipc";
import { AiPanel } from "../../ui/AiPanel";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { PromptCard } from "../../ui/PromptCard";
import { AiPick, SkillChips, SkillOverAlert, SkillPopup, useAiOverview, useSkillField, type ConnValue } from "../settings";
import { AttachMenu, attachmentKeys, AttachStatus, DropZone, type Attachment } from "./Attachments";
import { useAttachments } from "./useAttachments";
import { canSubmit, connRequest, COUNTS, DEFAULT_COUNT, promptError, providerError, toInput, type GenerateInput } from "./generateDraft";
import { GenerateTalk } from "./GenerateTalk";
import type { JobState } from "./useGenerateJob";
import styles from "./Generate.module.css";
import panel from "./GeneratePanel.module.css";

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
  /** 연결 오류·기본 AI 없음 안내 옆 설정 열기(F5·F22)·칩 메뉴 `모델 관리…`. */
  onOpenSettings?: () => void;
  /** 스킬 합계 초과 안내 옆 설정 열기(설정 창 스킬 절, F15). */
  onOpenSkills?: () => void;
  /** 작업 중이면 패널의 칸·단추를 모두 잠그고(접기 단추·입력 카드의 멈춤 단추 제외) 열린 팝업을 닫는다. */
  busy?: boolean;
  /** 작업 중 입력 카드 단추(= 취소, T21.11). */
  onStop?: () => void;
  /** 마지막 작업이 결과로 끝남 — 스킬 칩을 비운다(실패·취소면 남김, F15). */
  done?: boolean;
  /** 지금 작업 상태 — 본문 대화 줄의 AI 답(F21). */
  job?: JobState;
  /** '시안 만들기' 버튼(진행이 끝나면 부르는 쪽이 포커스를 돌린다). */
  goRef?: Ref<HTMLButtonElement>;
}

const SUGGESTIONS = ["L_GEN_SUGG_XMAS", "L_GEN_SUGG_SPRING", "L_GEN_SUGG_WEEKEND"] as const;

/** 패널 본문 소개와 제안 3개. 제안은 보내지 않고 입력칸에 채우기만 한다(ui.md AI 패널). */
function Intro({ onPick }: { onPick: (text: string) => void }) {
  return (
    <div className={panel.intro}>
      <h3>{format("L_GEN_INTRO_TITLE")}</h3>
      <p>
        {format("I_GEN_INTRO")}
        <br />
        {format("I_ATTACH_PHOTO")}
      </p>
      <div className={panel.sugg} data-testid="sugg">
        {SUGGESTIONS.map((key) => (
          <button key={key} type="button" onClick={() => onPick(format(key))}>
            <span>{format(key)}</span>
            <Icon name="right" />
          </button>
        ))}
      </div>
    </div>
  );
}

type PresetProps = Pick<Props, "presetList" | "presetError"> & { value: string | null; onChange: (id: string) => void };

/** 프리셋 선택(필수). 목록이 비었거나 못 읽으면 막고 줄 아래에 안내·오류. */
function PresetField({ presetList, presetError, value, onChange }: PresetProps) {
  const note = presetError ?? (presetList?.length === 0 ? format("I_PRESET_EMPTY") : null);
  return (
    <>
      <div className={panel.row}>
        <label className={panel.label} htmlFor="gen-preset">
          {format("L_FIELD_PRESET")}
        </label>
        <select
          id="gen-preset"
          data-testid="preset"
          className={panel.select}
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
      </div>
      {note && (
        <p id="gen-preset-note" className={presetError ? styles.err : styles.hint} role={presetError ? "alert" : undefined}>
          {note}
        </p>
      )}
    </>
  );
}

type PromptProps = {
  value: string;
  onChange: (prompt: string) => void;
  /** 고른 스킬 칩 이름(고른 순, F15). */
  chips: string[];
  inputRef: RefObject<HTMLTextAreaElement | null>;
  skill: ReturnType<typeof useSkillField>;
  onOpenSkills: () => void;
  onSend: () => void;
  canSend: boolean;
  busy: boolean;
  onStop: () => void;
  goRef?: Ref<HTMLButtonElement>;
  /** 카드 아래 줄 왼쪽(`+` 첨부 메뉴). */
  left: ReactNode;
};

/** 프롬프트(필수) 입력 카드와 맨 앞 `/`·`$` 스킬 칩(F15). 처음 열었을 때 빈 칸에 오류를 띄우지 않고, 한 번 입력하거나 떠나면 바로 보인다. */
function PromptField({ value, onChange, chips, inputRef, skill, onOpenSkills, onSend, canSend, busy, onStop, goRef, left }: PromptProps) {
  const [touched, setTouched] = useState(false);
  const err = touched ? promptError(value) : null;
  // 작업 중에도 카드의 단추(멈춤)는 눌려야 해 카드를 통째로 잠그지 않고 칩·왼쪽 칸·입력칸만 잠근다.
  const lock = (node: ReactNode) => (
    <fieldset className={panel.lock} disabled={busy}>
      {node}
    </fieldset>
  );
  return (
    <>
      <label className={panel.label} htmlFor="gen-prompt">
        {format("L_FIELD_PROMPT")}
      </label>
      <SkillPopup trigger={skill.trigger} id={skill.listId} up />
      <PromptCard
        top={chips.length > 0 && lock(<SkillChips names={chips} onRemove={skill.remove} />)}
        left={lock(left)}
        ref={inputRef}
        id="gen-prompt"
        data-testid="prompt"
        value={value}
        disabled={busy}
        {...skill.comboProps}
        aria-invalid={err ? true : undefined}
        aria-describedby={err ? "gen-prompt-err gen-prompt-hint" : "gen-prompt-hint"}
        onChange={(e) => {
          onChange(e.target.value);
          setTouched(true);
          skill.trigger.scan(e.target);
        }}
        onBlur={() => {
          setTouched(true);
          skill.comboProps.onBlur();
        }}
        max={L.promptMaxChars}
        onSend={onSend}
        sendLabel={format("L_GEN_SUBMIT")}
        canSend={canSend}
        busy={busy}
        onStop={onStop}
        stopLabel={format("L_CANCEL")}
        actionRef={goRef}
      />
      <small id="gen-prompt-hint" className="vh">
        {format("L_SKILL_PICK_HINT")}
      </small>
      {err && (
        <p id="gen-prompt-err" className={styles.err} role="alert">
          {err}
        </p>
      )}
      <SkillOverAlert error={skill.error} onOpen={onOpenSkills} />
    </>
  );
}

/** 시안 수 1~4 버튼 묶음. */
function CountField({ value, onChange }: { value: number; onChange: (count: number) => void }) {
  return (
    <div className={panel.row}>
      <span className={panel.label} id="gen-count-label">
        {format("L_FIELD_COUNT")}
      </span>
      <div className={panel.count} role="group" aria-labelledby="gen-count-label" data-testid="count">
        {COUNTS.map((n) => (
          <button key={n} type="button" aria-pressed={n === value} onClick={() => onChange(n)}>
            {n}
          </button>
        ))}
      </div>
    </div>
  );
}

/** 연결 오류 줄 + 설정 열기. 확인된 개요에서 고른 연결이 없으면 = 기본 AI 없음(F22): 오류 대신 안내. */
function ConnNote({ error, noDefault, onOpen }: { error: string; noDefault: boolean; onOpen: () => void }) {
  return (
    <div className={panel.note}>
      {noDefault ? (
        <p className={styles.hint}>{format("I_AI_PICK_DEFAULT")}</p>
      ) : (
        <p className={styles.err} role="alert">
          {error}
        </p>
      )}
      <button type="button" className={styles.btn} onClick={onOpen}>
        {format("L_GEN_OPEN_SETTINGS")}
      </button>
    </div>
  );
}

/** 스킬 칩(F15): 마지막 작업이 결과로 끝나면 비우고 실패·취소면 남긴다. */
function useChips(done: boolean) {
  const [chips, setChips] = useState<string[]>([]);
  const [wasDone, setWasDone] = useState(done);
  if (done !== wasDone) {
    setWasDone(done);
    if (done) setChips([]);
  }
  return { chips, setChips };
}

const IDLE: JobState = { phase: "idle", cancelled: false };

type BodyProps = { sent: string | null; job: JobState; busy: boolean; onPick: (text: string) => void; inputRef: RefObject<HTMLTextAreaElement | null> };

/** 패널 본문: 보내기 전에는 소개·제안(고르면 입력칸에 채우고 포커스), 보낸 뒤에는 대화 줄(F21). */
function PanelBody({ sent, job, busy, onPick, inputRef }: BodyProps) {
  if (sent !== null) return <GenerateTalk prompt={sent} state={job} />;
  return (
    <fieldset className={panel.lock} disabled={busy}>
      <Intro
        onPick={(text) => {
          onPick(text);
          inputRef.current?.focus();
        }}
      />
    </fieldset>
  );
}

/** 왼쪽 AI 패널(F5 입력, F21 배치): 본문 소개·제안(보낸 뒤에는 대화 줄), 맨 아래 고정 옵션 줄(프리셋·시안 수·첨부)·입력 카드(보내기 = 시안 만들기)·연결 줄. */
export function GenerateForm({ title, presetList, presetError, onPresetChange, onSubmit, onOpenSettings, onOpenSkills, busy = false, onStop, done = false, job = IDLE, goRef }: Props) {
  const [picked, setPicked] = useState<string | null>(null);
  // 마지막으로 보낸 프롬프트(대화 줄). 작업 상태처럼 화면 메모리라 화면을 떠나면 사라진다.
  const [sent, setSent] = useState<string | null>(null);
  const [prompt, setPrompt] = useState("");
  const { chips, setChips } = useChips(done);
  const promptRef = useRef<HTMLTextAreaElement>(null);
  const skill = useSkillField("generate", { chips, onChips: setChips, onText: setPrompt, inputRef: promptRef });
  const [count, setCount] = useState(DEFAULT_COUNT);
  const [files, setFiles] = useState<Attachment[]>([]);
  const att = useAttachments({ files, onChange: setFiles, locked: busy });
  // 이번 요청의 연결·모델·강도(설정에 저장 안 함). null 이면 칩이 확인된 개요로 처음 값(기본 AI)을 정한다.
  const [conn, setConn] = useState<ConnValue | null>(null);
  const { overview } = useAiOverview();
  const { provider, choice } = connRequest(overview, conn);

  // 고른 프리셋이 목록에 없으면(처음·삭제됨) 첫 항목.
  const presetId = presetList?.find((p) => p.id === picked)?.id ?? presetList?.[0]?.id ?? null;
  const draft = { presetId, prompt, count, attachments: attachmentKeys(files), provider };
  const providerErr = providerError(overview, provider);
  // 첨부를 가져오는 중이면 만들기를 막는다(그 파일이 빠진 채 보내지 않게).
  const ready = canSubmit(draft) && provider !== null && !att.busy && !providerErr && !skill.error;

  const submit = () => {
    const attached = files.flatMap(({ key, name, mime, w, h }) => (key ? [{ key, name, mime, w, h }] : []));
    const skills = chips.length > 0 && { skills: chips };
    if (presetId === null || provider === null || !ready) return;
    const input = toInput({ ...draft, presetId, provider });
    setSent(input.prompt);
    onSubmit({ ...input, ...(choice && { choice }), ...skills }, attached);
  };
  const openSettings = () => onOpenSettings?.();

  // 진행 중에는 본문·입력을 잠그고 접기 단추와 입력 카드의 멈춤 단추만 둔다. 늘 붙어 있어 입력·첨부가 실패·취소 뒤에도 그대로다.
  const footer = (
    <div className={panel.lock}>
      <fieldset className={panel.lock} disabled={busy}>
        <div className={panel.opts} data-testid="opts">
          <PresetField
            presetList={presetList}
            presetError={presetError}
            value={presetId}
            onChange={(id) => {
              setPicked(id);
              onPresetChange?.(id);
            }}
          />
          <CountField value={count} onChange={setCount} />
          <AttachStatus att={att} files={files} />
        </div>
        {providerErr && <ConnNote error={providerErr} noDefault={provider === null} onOpen={openSettings} />}
      </fieldset>
      <PromptField
        value={prompt}
        onChange={setPrompt}
        chips={chips}
        inputRef={promptRef}
        skill={skill}
        onOpenSkills={() => onOpenSkills?.()}
        onSend={submit}
        canSend={ready}
        busy={busy}
        onStop={() => onStop?.()}
        goRef={goRef}
        left={<AttachMenu att={att} />}
      />
      <AiPick value={conn} onChange={setConn} place="generate" lastProvider={null} onManage={openSettings} disabled={busy} />
      <small className={styles.hint}>{format("I_GEN_DURATION")}</small>
    </div>
  );
  return (
    <DropZone att={att}>
      <AiPanel title={title} icon="spark" foldLabel={format("L_AIP_FOLD")} unfoldLabel={format("L_AIP_UNFOLD")} footer={footer}>
        <PanelBody sent={sent} job={job} busy={busy} onPick={setPrompt} inputRef={promptRef} />
      </AiPanel>
    </DropZone>
  );
}
