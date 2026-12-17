import { useState, type RefObject } from "react";
import { limits as L } from "../../domain";
import type { AiOverview, jobs } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { PromptCard } from "../../ui/PromptCard";
import {
  AiPick,
  providerError,
  requestChoice,
  SkillChips,
  SkillOverAlert,
  SkillPopup,
  useAiOverview,
  useGeneral,
  useSkillField,
  type ConnValue,
} from "../settings";
import styles from "./Chat.module.css";

/** 칩 값 → 보낼 연결 id(null = 고를 연결 없음)와 choice(생성 화면 connRequest 와 같은 규칙: 고른 연결의 설정값에 이번 요청 모델·강도를 덮음). */
function connRequest(ov: AiOverview | null, v: ConnValue | null): { provider: string | null; choice: jobs.GenerateChoice | null } {
  if (!ov || !v) return { provider: null, choice: null };
  const base = requestChoice(ov, v.pick);
  return { provider: v.pick, choice: base && { ...base, model: v.model ?? base.model, effort: v.effort ?? base.effort } };
}

export interface ChatComposerProps {
  /** 프로젝트 마지막 사용 제공자 id. */
  lastProvider: string | null;
  /** 입력칸 문장(취소·실패 뒤에도 남기도록 부르는 쪽이 가진다). */
  text: string;
  onText: (text: string) => void;
  /** 고른 스킬 칩 이름(고른 순, F15). 문장과 같이 부르는 쪽이 가진다. */
  chips: string[];
  onChips: (update: (chips: string[]) => string[]) => void;
  busy: boolean;
  /** null = 멈춤 없음(결과 적용·덮어쓰기 확인 중) — 카드 단추는 꺼진 보내기로 남는다. */
  onCancel: (() => void) | null;
  /** 앞뒤 공백을 뺀 문장, 고른 제공자 id, 이번 요청만의 모델·강도(null = 그 제공자 설정값). 스킬은 부르는 쪽이 가진 chips. */
  onSend: (text: string, provider: string, choice: jobs.GenerateChoice | null) => void;
  onOpenSettings: () => void;
  /** 스킬 합계 초과 안내 옆 설정 열기(설정 창 스킬 절, F15). */
  onOpenSkills: () => void;
  inputRef: RefObject<HTMLTextAreaElement | null>;
}

/** 수정 요청 입력(F7·F21): 입력 카드(스킬 칩·입력칸·글자 수·보내기↔멈춤) + 카드 밖 연결·모델 줄 + 연결·스킬 오류와 설정 열기. 스킬 팝업은 카드 위로(패널 맨 아래 고정). 편집기 카드에는 첨부가 없다. */
export function ChatComposer({ inputRef, ...p }: ChatComposerProps) {
  const { overview } = useAiOverview();
  const general = useGeneral();
  const skill = useSkillField("edit", { ...p, inputRef });
  // 이번 요청의 연결·모델·강도(설정에 저장 안 함). null 이면 AiPick 이 마지막 사용 연결 → 기본 AI 순으로 채운다(F22).
  const [conn, setConn] = useState<ConnValue | null>(null);
  const { provider, choice } = connRequest(overview, conn);
  // 프로젝트 기록의 id 는 문자열이라 연결 표에 있는 것만 마지막 연결로 넘긴다(없는 id 는 어차피 처음 값에 안 쓰임).
  const last = overview?.conns.find((c) => c.id === p.lastProvider)?.id ?? null;
  // 직접 고른 연결이 못 쓰게 돼도 칩은 그대로 두고 여기서 막는다(F5 예외, 자동 전환 없음).
  const provErr = providerError(overview, provider);
  // 확인 뒤 고른 연결이 없음 = 기본 AI 도 마지막 연결도 없음(F22) — 오류 대신 고르라는 안내.
  const noDefault = provErr !== null && provider === null;
  const n = [...p.text.trim()].length;
  const field = format("L_FIELD_EDIT_MESSAGE");
  const textErr = n > L.editMessageMaxChars ? formatError({ code: "E_RANGE", params: { field, min: 1, max: L.editMessageMaxChars } }) : null;
  const canSend = !p.busy && n > 0 && !textErr && !provErr && !skill.error && provider !== null;
  return (
    <div className={styles.composer} data-testid="composer">
      <label className={styles.label} htmlFor="edit-chat">
        {field}
      </label>
      <SkillPopup trigger={skill.trigger} id={skill.listId} up />
      <PromptCard
        top={<SkillChips names={p.chips} onRemove={skill.remove} />}
        ref={inputRef}
        id="edit-chat"
        data-testid="chat"
        value={p.text}
        placeholder={format("I_EDIT_CHAT_EMPTY")}
        {...skill.comboProps}
        aria-invalid={textErr ? true : undefined}
        aria-describedby={textErr ? "edit-chat-err edit-chat-hint" : "edit-chat-hint"}
        spellCheck={general?.spellcheck}
        onChange={(e) => {
          p.onText(e.target.value);
          skill.trigger.scan(e.target);
        }}
        max={L.editMessageMaxChars}
        onSend={() => {
          if (canSend) p.onSend(p.text.trim(), provider, choice);
        }}
        sendLabel={format("L_EDIT_SEND")}
        canSend={canSend}
        busy={p.busy && p.onCancel !== null}
        onStop={() => p.onCancel?.()}
        stopLabel={format("L_CANCEL")}
      />
      <small id="edit-chat-hint" className="vh">
        {format("L_SKILL_PICK_HINT")}
      </small>
      {textErr && (
        <p id="edit-chat-err" className={styles.err} role="alert">
          {textErr}
        </p>
      )}
      <AiPick value={conn} onChange={setConn} place="editor" lastProvider={last} onManage={p.onOpenSettings} disabled={p.busy} />
      <SkillOverAlert error={skill.error} onOpen={p.onOpenSkills} />
      {provErr && (
        <div className={styles.errRow}>
          {noDefault ? (
            <p className={styles.label}>{format("I_AI_PICK_DEFAULT")}</p>
          ) : (
            <p className={styles.err} role="alert">
              {provErr}
            </p>
          )}
          <button type="button" className={styles.btn} onClick={p.onOpenSettings}>
            {format("L_GEN_OPEN_SETTINGS")}
          </button>
        </div>
      )}
    </div>
  );
}
