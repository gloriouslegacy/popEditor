import { useEffect, useId, useRef, useState, type ComponentProps, type RefObject, type SyntheticEvent } from "react";
import { limits as L, type ChatEntry } from "../../domain";
import type { AiOverview, AppError, jobs } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { FailPanel } from "../generate";
import {
  autoTarget,
  ConnChip,
  providerError,
  requestChoice,
  SkillChips,
  skillComboProps,
  SkillPopup,
  skillsOver,
  useAiOverview,
  useGeneral,
  useSkills,
  useSkillTrigger,
  type ConnValue,
} from "../settings";
import { EditProgress } from "./EditProgress";
import styles from "./Chat.module.css";

type FailProps = ComponentProps<typeof FailPanel>;

/** 빈 대화의 예시 요청(F7 입력 2026-12-10) — 누르면 입력칸에 채우기만 한다. */
const EXAMPLES = ["L_EDIT_EX_TITLE", "L_EDIT_EX_PRICE", "L_EDIT_EX_CONTRAST", "L_EDIT_EX_LOGO"];

/**
 * 칩 값 → 보낼 연결 id(null = 고를 연결 없음)와 choice(생성 화면 connRequest 와 같은 규칙: 고른 연결의 설정값에 이번 요청 모델·강도를 덮음).
 * jobs_edit 는 auto 를 받지 않아 자동이면 자동 대상 id 를 보내고 choice 는 없다(그 연결의 설정값).
 */
function connRequest(ov: AiOverview | null, v: ConnValue | null): { provider: string | null; choice: jobs.GenerateChoice | null } {
  if (!ov || !v) return { provider: null, choice: null };
  if (v.pick === "auto") return { provider: autoTarget(ov)?.id ?? null, choice: null };
  const base = requestChoice(ov, v.pick);
  return { provider: v.pick, choice: base && { ...base, model: v.model ?? base.model, effort: v.effort ?? base.effort } };
}

/** AI 줄(F7 출력): `<이름>: <요약>` · `<이름>: <코드>: <문구>`(취소 포함) · `<이름>: 적용 안 함`. */
function replyText(e: ChatEntry): string {
  const provider = e.provider.name;
  if (e.result === "ok") return format("L_EDIT_REPLY", { provider, text: e.summary });
  if (e.result === "failed") return format("L_EDIT_REPLY_FAILED", { provider, code: e.code, message: e.message });
  return format("L_EDIT_REPLY", { provider, text: format("L_EDIT_NOT_APPLIED") });
}

interface Props {
  /** 저장된 대화 기록(시간 순). 표시만 한다. */
  entries: ChatEntry[];
  /** 프로젝트 마지막 사용 제공자 id. */
  lastProvider: string | null;
  /** 시안에 이미지 요소가 있음 → 설명 글 전달 안내. */
  hasImage: boolean;
  /** 입력칸 문장(취소·실패 뒤에도 남기도록 부르는 쪽이 가진다). */
  text: string;
  onText: (text: string) => void;
  /** 고른 스킬 칩 이름(고른 순, F15). 문장과 같이 부르는 쪽이 가진다. */
  chips: string[];
  onChips: (update: (chips: string[]) => string[]) => void;
  busy: boolean;
  /** 진행 중 경과 초. */
  elapsed: number;
  fail: FailProps["state"] | null;
  /** 앞뒤 공백을 뺀 문장, 고른 제공자 id, 이번 요청만의 모델·강도(null = 그 제공자 설정값). 스킬은 부르는 쪽이 가진 chips. */
  onSend: (text: string, provider: string, choice: jobs.GenerateChoice | null) => void;
  /** null = 취소 버튼 숨김(결과 적용·덮어쓰기 확인 중). */
  onCancel: (() => void) | null;
  onRetry: FailProps["onRetry"];
  onOpenSettings: () => void;
  /** 스킬 합계 초과 안내 옆 설정 열기(설정 창 스킬 절, F15). */
  onOpenSkills: () => void;
}

type ComposerProps = Pick<Props, "lastProvider" | "text" | "onText" | "chips" | "onChips" | "busy" | "onSend" | "onOpenSettings" | "onOpenSkills"> & {
  inputRef: RefObject<HTMLTextAreaElement | null>;
};

/**
 * 입력칸 맨 앞 `/`·`$` 스킬 칩(F15). 팝업은 입력칸 위로(대화 칸 입력은 화면 아래쪽), 목록 id 는 생성 입력칸과 겹치지 않게 useId.
 * 입력칸을 떠나면 팝업을 닫고, 칩 `×` 뒤에는 입력칸으로 포커스. error = 보낼 수 없는 칩·합계 초과.
 */
function useChatSkills({ chips, onChips, onText, inputRef }: Pick<ComposerProps, "chips" | "onChips" | "onText" | "inputRef">) {
  const listId = useId();
  const { rows } = useSkills();
  const trigger = useSkillTrigger("edit", chips, (name, rest) => {
    onChips((c) => [...c, name]);
    onText(rest);
  });
  const remove = (name: string) => {
    onChips((c) => c.filter((n) => n !== name));
    inputRef.current?.focus();
  };
  const fieldProps = {
    ...skillComboProps(trigger, listId),
    onSelect: (e: SyntheticEvent<HTMLTextAreaElement>) => trigger.scan(e.currentTarget),
    onKeyDown: trigger.onKeyDown,
    onBlur: trigger.close,
  };
  return { trigger, listId, fieldProps, remove, error: skillsOver(rows ?? [], "edit", chips) };
}

/** 스킬 합계 초과·쓸 수 없는 칩 안내 + 설정 열기(스킬 절) — 보내기를 막는 동안 입력칸 아래(F15). */
function SkillAlert({ error, onOpen }: { error: AppError; onOpen: () => void }) {
  return (
    <div className={styles.errRow} role="alert">
      <p className={styles.err}>{formatError(error)}</p>
      <button type="button" className={styles.btn} onClick={onOpen}>
        {format("L_SKILL_OPEN_SETTINGS")}
      </button>
    </div>
  );
}

/** 수정 요청 입력(F7): 스킬 칩 + 입력칸 + 안쪽 연결 칩 + 연결·스킬 오류와 설정 열기 + 보내기. */
function Composer({ inputRef, ...p }: ComposerProps) {
  const { overview } = useAiOverview();
  const general = useGeneral();
  const skill = useChatSkills({ ...p, inputRef });
  // 이번 요청의 연결·모델·강도(설정에 저장 안 함). null 이면 칩이 마지막 사용 연결 → 자동 순으로 채운다(T7.9·T12.20).
  const [conn, setConn] = useState<ConnValue | null>(null);
  const { provider, choice } = connRequest(overview, conn);
  // 직접 고른 연결이 못 쓰게 돼도 칩은 그대로 두고 여기서 막는다(F5 예외, 자동 전환 없음).
  const provErr = providerError(overview, provider, false);
  // E_NO_PROVIDER 면 칩 글자가 이미 그 문구라 줄을 따로 두지 않는다.
  const connAlert = provErr === formatError({ code: "E_NO_PROVIDER" }) ? null : provErr;
  const n = [...p.text.trim()].length;
  const field = format("L_FIELD_EDIT_MESSAGE");
  const textErr = n > L.editMessageMaxChars ? formatError({ code: "E_RANGE", params: { field, min: 1, max: L.editMessageMaxChars } }) : null;
  const canSend = !p.busy && n > 0 && !textErr && !provErr && !skill.error && provider !== null;
  return (
    <form
      className={styles.composer}
      data-testid="composer"
      onSubmit={(e) => {
        e.preventDefault();
        if (canSend) p.onSend(p.text.trim(), provider, choice);
      }}
    >
      <label className={styles.label} htmlFor="edit-chat">
        {field}
      </label>
      <SkillChips names={p.chips} onRemove={skill.remove} />
      <div className={styles.box}>
        <SkillPopup trigger={skill.trigger} id={skill.listId} up />
        <textarea
          ref={inputRef}
          id="edit-chat"
          data-testid="chat"
          className={styles.input}
          value={p.text}
          {...skill.fieldProps}
          aria-invalid={textErr ? true : undefined}
          aria-describedby={textErr ? "edit-chat-err edit-chat-hint" : "edit-chat-hint"}
          spellCheck={general?.spellcheck}
          onChange={(e) => {
            p.onText(e.target.value);
            skill.trigger.scan(e.target);
          }}
        />
        <div className={styles.connSlot}>
          <ConnChip value={conn} onChange={setConn} lastProvider={p.lastProvider} onManage={p.onOpenSettings} disabled={p.busy} popoverFill />
        </div>
      </div>
      <small id="edit-chat-hint" className={styles.label}>
        {format("L_SKILL_PICK_HINT")}
      </small>
      {textErr && (
        <p id="edit-chat-err" className={styles.err} role="alert">
          {textErr}
        </p>
      )}
      {skill.error && <SkillAlert error={skill.error} onOpen={p.onOpenSkills} />}
      {provErr && (
        <div className={styles.errRow}>
          {connAlert && (
            <p className={styles.err} role="alert">
              {connAlert}
            </p>
          )}
          <button type="button" className={styles.btn} onClick={p.onOpenSettings}>
            {format("L_GEN_OPEN_SETTINGS")}
          </button>
        </div>
      )}
      <button type="submit" data-testid="send" className={`${styles.btn} ${styles.send}`} disabled={!canSend}>
        {format("L_EDIT_SEND")}
      </button>
    </form>
  );
}

/** 편집기 AI 대화 칸(F7): 이미지 안내·기록·진행/실패·수정 요청 입력. */
export function ChatPane(p: Props) {
  const log = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  // 새 기록이 붙으면 맨 아래로.
  useEffect(() => {
    const el = log.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [p.entries.length]);
  return (
    <section className={styles.chat} aria-labelledby="edit-chat-title">
      <h2 id="edit-chat-title" className={styles.title}>
        {format("L_EDIT_CHAT")}
      </h2>
      {p.hasImage && (
        <p className={styles.note} data-testid="imgNote">
          {format("I_EDIT_IMG_NOTE")}
        </p>
      )}
      <div ref={log} className={styles.msgs} data-testid="msgs" role="log" tabIndex={0} aria-labelledby="edit-chat-title">
        {p.entries.length === 0 && (
          <>
            <p id="edit-chat-empty" className={styles.empty}>
              {format("I_EDIT_CHAT_EMPTY")}
            </p>
            <div role="group" aria-labelledby="edit-chat-empty" className={styles.examples}>
              {EXAMPLES.map((key) => (
                <button
                  key={key}
                  type="button"
                  className={`${styles.btn} ${styles.example}`}
                  disabled={p.busy}
                  onClick={() => {
                    p.onText(format(key));
                    input.current?.focus();
                  }}
                >
                  {format(key)}
                </button>
              ))}
            </div>
          </>
        )}
        {p.entries.map((e, i) => (
          <div key={`${e.at}-${i}`} className={styles.turn}>
            <p className={styles.me}>{e.user}</p>
            <p className={e.result === "failed" ? styles.failed : undefined}>{replyText(e)}</p>
          </div>
        ))}
      </div>
      {p.busy ? (
        <EditProgress sec={p.elapsed} onCancel={p.onCancel} />
      ) : (
        p.fail && (
          <div className={styles.fail}>
            <FailPanel state={p.fail} onRetry={p.onRetry} onOpenSettings={p.onOpenSettings} title="L_EDIT_FAIL_TITLE" hint="I_EDIT_KEPT" />
          </div>
        )
      )}
      <Composer {...p} inputRef={input} />
    </section>
  );
}
