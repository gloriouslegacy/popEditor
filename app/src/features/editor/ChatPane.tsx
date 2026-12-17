import { useEffect, useRef, type ComponentProps } from "react";
import type { ChatEntry } from "../../domain";
import { AiPanel } from "../../ui/AiPanel";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { FailPanel } from "../generate";
import { ChatComposer, type ChatComposerProps } from "./ChatComposer";
import { EditProgress } from "./EditProgress";
import styles from "./Chat.module.css";

type FailProps = ComponentProps<typeof FailPanel>;

/** 빈 대화의 제안 3개(F7 입력·F21 목업) — 누르면 입력칸에 채우기만 한다. */
const SUGGESTIONS = ["L_EDIT_EX_TITLE", "L_EDIT_EX_PRICE", "L_EDIT_EX_CONTRAST"];

/** AI 줄(F7 출력): `<이름>: <요약>` · `<이름>: <코드>: <문구>`(취소 포함) · `<이름>: 적용 안 함`. */
function replyText(e: ChatEntry): string {
  const provider = e.provider.name;
  if (e.result === "ok") return format("L_EDIT_REPLY", { provider, text: e.summary });
  if (e.result === "failed") return format("L_EDIT_REPLY_FAILED", { provider, code: e.code, message: e.message });
  return format("L_EDIT_REPLY", { provider, text: format("L_EDIT_NOT_APPLIED") });
}

interface Props extends Omit<ChatComposerProps, "inputRef"> {
  /** 저장된 대화 기록(시간 순). 표시만 한다. */
  entries: ChatEntry[];
  /** 시안에 이미지 요소가 있음 → 설명 글 전달 안내. */
  hasImage: boolean;
  /** 진행 중 경과 초. */
  elapsed: number;
  fail: FailProps["state"] | null;
  onRetry: FailProps["onRetry"];
}

/** 편집기 왼쪽 AI 패널(F7·F21): 본문(이미지 안내·빈 대화 소개·제안·기록)만 스크롤, 맨 아래 진행/실패·수정 요청 입력. */
export function ChatPane(p: Props) {
  const log = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  // 새 기록이 붙으면 맨 아래로. 스크롤하는 것은 AiPanel 본문(기록의 부모)이다.
  useEffect(() => {
    const box = log.current?.parentElement;
    if (box) box.scrollTop = box.scrollHeight;
  }, [p.entries.length]);
  // 입력칸에 쓴 것처럼 채워 onChange(문장·스킬 `/` 팝업 판정)를 그대로 탄다. 보내지는 않는다.
  // shortcut: 입력칸이 이미 같은 값이면 onChange 가 안 불려 `/` 팝업이 다시 열리지 않음, 사용자가 불편을 말하면 다시 본다.
  const fill = (v: string) => {
    const el = input.current;
    if (!el) return;
    el.focus();
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(el, v);
    el.dispatchEvent(new Event("input", { bubbles: true }));
  };
  const footer = (
    <>
      {p.busy ? (
        <EditProgress sec={p.elapsed} />
      ) : (
        p.fail && (
          <div className={styles.fail}>
            <FailPanel state={p.fail} onRetry={p.onRetry} onOpenSettings={p.onOpenSettings} title="L_EDIT_FAIL_TITLE" hint="I_EDIT_KEPT" inline />
          </div>
        )
      )}
      <ChatComposer {...p} inputRef={input} />
    </>
  );
  return (
    <AiPanel title={format("L_EDIT_CHAT")} icon="spark" foldLabel={format("L_AIP_FOLD")} unfoldLabel={format("L_AIP_UNFOLD")} footer={footer}>
      {p.hasImage && (
        <p className={styles.note} data-testid="imgNote">
          {format("I_EDIT_IMG_NOTE")}
        </p>
      )}
      {p.entries.length === 0 ? (
        <div className={styles.intro} data-testid="intro">
          <h3 id="edit-chat-intro">{format("L_EDIT_INTRO_TITLE")}</h3>
          <p className={styles.introText}>
            {format("I_EDIT_INTRO")}
            <br />
            {format("I_EDIT_INTRO_SEL")}
          </p>
          <div role="group" aria-labelledby="edit-chat-intro" className={styles.suggs}>
            {SUGGESTIONS.map((key) => (
              <button key={key} type="button" className={styles.sugg} disabled={p.busy} onClick={() => fill(format(key))}>
                <span>{format(key)}</span>
                <Icon name="right" />
              </button>
            ))}
          </div>
          <button type="button" className={styles.skillLoad} disabled={p.busy} onClick={() => fill("/")}>
            {`/ ${format("L_AIP_SKILL_LOAD")}`}
          </button>
        </div>
      ) : (
        <div ref={log} className={styles.msgs} data-testid="msgs" role="log" tabIndex={0} aria-label={format("L_EDIT_CHAT")}>
          {p.entries.map((e, i) => (
            <div key={`${e.at}-${i}`} className={styles.turn}>
              <p className={styles.me}>{e.user}</p>
              <p className={e.result === "failed" ? styles.failed : undefined}>{replyText(e)}</p>
            </div>
          ))}
        </div>
      )}
    </AiPanel>
  );
}
