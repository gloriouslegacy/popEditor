import { format } from "../../ui/messages";
import type { JobState } from "./useGenerateJob";
import panel from "./GeneratePanel.module.css";

/** AI 답 한 줄. 0안 결과는 실패와 같은 줄(시안 비교 목록이 바뀌지 않고 오른쪽 상태 줄이 이유를 보인다). */
function reply(s: JobState): string | null {
  switch (s.phase) {
    case "idle":
      return s.cancelled ? format("E_CANCELLED") : null;
    case "running":
      return format("I_GEN_RUNNING");
    case "done":
      return format(s.designs.length > 0 ? "I_GEN_TALK_DONE" : "I_GEN_TALK_FAIL", { n: s.designs.length });
    case "failed":
      return format("I_GEN_TALK_FAIL");
  }
}

/**
 * AI 패널 대화 줄(F21): 마지막으로 보낸 프롬프트와 작업 상태에서 계산한 답. 저장하지 않는다.
 * 읽어 주기는 오른쪽 상태 줄이 하므로 여기는 live 영역이 아니다.
 */
export function GenerateTalk({ prompt, state }: { prompt: string; state: JobState }) {
  const text = reply(state);
  const who = state.phase === "idle" ? null : state.provider?.name;
  return (
    <div className={panel.talk} data-testid="talk">
      <p className={panel.me}>{prompt}</p>
      {text && (
        <p>
          {who && <small>{who}</small>}
          {text}
        </p>
      )}
    </div>
  );
}
