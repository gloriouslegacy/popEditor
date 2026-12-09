import { useEffect, useRef, useState, type ComponentProps, type RefObject } from "react";
import { limits as L, type ChatEntry } from "../../domain";
import type { AiOverview, jobs } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { FailPanel } from "../generate";
import { statusKey } from "../settings";
import { EditProgress } from "./EditProgress";
import { ModelChip } from "./ModelChip";
import styles from "./Chat.module.css";

type FailProps = ComponentProps<typeof FailPanel>;

/** 빈 대화의 예시 요청(F7 입력 2026-12-10) — 누르면 입력칸에 채우기만 한다. */
const EXAMPLES = ["L_EDIT_EX_TITLE", "L_EDIT_EX_PRICE", "L_EDIT_EX_CONTRAST", "L_EDIT_EX_LOGO"];

/** 기본 제공자(F7 입력): 마지막 사용 제공자가 지금 사용 가능하면 그것, 아니면 F2 기본 제공자(없으면 null). */
function initialProvider(ov: AiOverview | null, last: string | null): string | null {
  if (!ov) return null;
  const usable = ov.rows.some((r) => r.id === last && r.unusableReason === null);
  return usable ? last : ov.defaultProvider;
}

/** 제공자 검사(F7 예외 = F5 실행 전 판정). 첫 상태 확인 전은 막지 않는다 — 최종 판정은 백엔드. */
function providerError(ov: AiOverview | null, id: string | null): string | null {
  if (!ov || ov.badge === "checking") return null;
  if (id === null) return formatError({ code: "E_NO_PROVIDER" });
  const row = ov.rows.find((r) => r.id === id);
  if (!row?.unusableReason) return null;
  return formatError({ code: "E_PROVIDER_UNUSABLE", params: { provider: row.displayName, status: format(statusKey(row)) } });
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
  /** settings 의 AI 개요(null = 아직 못 받음). */
  overview: AiOverview | null;
  /** 프로젝트 마지막 사용 제공자 id. */
  lastProvider: string | null;
  /** 시안에 이미지 요소가 있음 → 설명 글 전달 안내. */
  hasImage: boolean;
  /** 입력칸 문장(취소·실패 뒤에도 남기도록 부르는 쪽이 가진다). */
  text: string;
  onText: (text: string) => void;
  busy: boolean;
  /** 진행 중 경과 초. */
  elapsed: number;
  fail: FailProps["state"] | null;
  /** 앞뒤 공백을 뺀 문장, 고른 제공자 id, 이번 요청만의 모델·강도(null = 그 제공자 설정값). */
  onSend: (text: string, provider: string, choice: jobs.GenerateChoice | null) => void;
  /** null = 취소 버튼 숨김(결과 적용·덮어쓰기 확인 중). */
  onCancel: (() => void) | null;
  onRetry: FailProps["onRetry"];
  onOpenSettings: () => void;
}

type ComposerProps = Pick<Props, "overview" | "lastProvider" | "text" | "onText" | "busy" | "onSend" | "onOpenSettings"> & {
  inputRef: RefObject<HTMLTextAreaElement | null>;
};

/** 수정 요청 입력(F7): 입력칸 + 안쪽 제공자·모델 칩 + 제공자 오류·설정 열기 + 보내기. */
function Composer({ inputRef, ...p }: ComposerProps) {
  const [picked, setPicked] = useState<string | null>(null);
  const provider = picked ?? initialProvider(p.overview, p.lastProvider);
  // 이번 요청만의 모델·강도(설정에 저장 안 함). 제공자가 바뀌면 버린다(F5 와 같음).
  const [choice, setChoice] = useState<jobs.GenerateChoice | null>(null);
  if (choice && choice.provider !== provider) setChoice(null);
  const provErr = providerError(p.overview, provider);
  const n = [...p.text.trim()].length;
  const field = format("L_FIELD_EDIT_MESSAGE");
  const textErr = n > L.editMessageMaxChars ? formatError({ code: "E_RANGE", params: { field, min: 1, max: L.editMessageMaxChars } }) : null;
  const canSend = !p.busy && n > 0 && !textErr && !provErr && provider !== null;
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
      <div className={styles.box}>
        <textarea
          ref={inputRef}
          id="edit-chat"
          data-testid="chat"
          className={styles.input}
          value={p.text}
          aria-invalid={textErr ? true : undefined}
          aria-describedby={textErr ? "edit-chat-err" : undefined}
          onChange={(e) => p.onText(e.target.value)}
        />
        <ModelChip
          overview={p.overview}
          provider={provider}
          choice={choice}
          onProvider={(id) => {
            setPicked(id);
            setChoice(null);
          }}
          onChoice={setChoice}
          disabled={p.busy}
          describedBy={provErr ? "edit-prov-err" : undefined}
        />
      </div>
      {textErr && (
        <p id="edit-chat-err" className={styles.err} role="alert">
          {textErr}
        </p>
      )}
      {provErr && (
        <div className={styles.errRow}>
          <p id="edit-prov-err" className={styles.err} role="alert">
            {provErr}
          </p>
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
