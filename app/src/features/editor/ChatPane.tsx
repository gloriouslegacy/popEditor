import { useEffect, useRef, useState, type ComponentProps } from "react";
import { limits as L, type ChatEntry } from "../../domain";
import type { AiOverview } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { FailPanel, ProviderField } from "../generate";
import { statusKey } from "../settings";
import { EditProgress } from "./EditProgress";
import styles from "./Chat.module.css";

type FailProps = ComponentProps<typeof FailPanel>;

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
  /** 앞뒤 공백을 뺀 문장과 고른 제공자 id. */
  onSend: (text: string, provider: string) => void;
  /** null = 취소 버튼 숨김(결과 적용·덮어쓰기 확인 중). */
  onCancel: (() => void) | null;
  onRetry: FailProps["onRetry"];
  onOpenSettings: () => void;
}

/** 편집기 AI 대화 칸(F7): 제공자·이미지 안내·기록·진행/실패·수정 요청 입력. */
export function ChatPane(p: Props) {
  const [picked, setPicked] = useState<string | null>(null);
  const provider = picked ?? initialProvider(p.overview, p.lastProvider);
  const provErr = providerError(p.overview, provider);
  const n = [...p.text.trim()].length;
  const field = format("L_FIELD_EDIT_MESSAGE");
  const textErr = n > L.editMessageMaxChars ? formatError({ code: "E_RANGE", params: { field, min: 1, max: L.editMessageMaxChars } }) : null;
  const canSend = !p.busy && n > 0 && !textErr && !provErr && provider !== null;
  const log = useRef<HTMLDivElement>(null);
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
      <div className={styles.prov}>
        <ProviderField overview={p.overview} value={provider} error={provErr} onChange={setPicked} onOpenSettings={p.onOpenSettings} allowAuto={false} />
      </div>
      {p.hasImage && (
        <p className={styles.note} data-testid="imgNote">
          {format("I_EDIT_IMG_NOTE")}
        </p>
      )}
      <div ref={log} className={styles.msgs} data-testid="msgs" role="log" tabIndex={0} aria-labelledby="edit-chat-title">
        {p.entries.length === 0 && <p className={styles.empty}>{format("I_EDIT_CHAT_EMPTY")}</p>}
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
      <form
        className={styles.composer}
        data-testid="composer"
        onSubmit={(e) => {
          e.preventDefault();
          if (canSend) p.onSend(p.text.trim(), provider);
        }}
      >
        <label className={styles.label} htmlFor="edit-chat">
          {field}
        </label>
        <textarea
          id="edit-chat"
          data-testid="chat"
          className={styles.input}
          value={p.text}
          aria-invalid={textErr ? true : undefined}
          aria-describedby={textErr ? "edit-chat-err" : undefined}
          onChange={(e) => p.onText(e.target.value)}
        />
        {textErr && (
          <p id="edit-chat-err" className={styles.err} role="alert">
            {textErr}
          </p>
        )}
        <button type="submit" data-testid="send" className={`${styles.btn} ${styles.send}`} disabled={!canSend}>
          {format("L_EDIT_SEND")}
        </button>
      </form>
    </section>
  );
}
