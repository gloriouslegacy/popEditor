import { useEffect, useRef, useState } from "react";
import type { LayoutDeps } from "../../canvas";
import type { ProjectAttachment } from "../../ipc";
import { format } from "../../ui/messages";
import { FailPanel } from "./FailPanel";
import type { GenerateInput } from "./generateDraft";
import { ProgressPanel } from "./ProgressPanel";
import { ResultGallery, resultText, type DoneState, type SentRequest } from "./ResultGallery";
import { useGenerateJob, type JobState } from "./useGenerateJob";
import styles from "./Generate.module.css";

/** 늘 있는 읽어 주는 줄의 글. 진행·실패는 아래 묶음이 같은 내용을 보이므로 줄은 화면에서 감춘다. */
function statusText(s: JobState): string {
  if (s.phase === "idle") return format(s.cancelled ? "E_CANCELLED" : "I_GEN_READY");
  if (s.phase === "running") return format(s.retrying ? "I_GEN_RETRYING" : "I_GEN_RUNNING");
  return s.phase === "done" ? resultText(s) : "";
}

/** 결과 카드가 있는 결과인가. */
const showsCards = (s: JobState): s is DoneState => s.phase === "done" && s.designs.length > 0;

/** 생성 작업 + 마지막으로 보낸 요청 + '시안 만들기' 포커스 복귀. 요청 = 폼 값 + templateId + provider(자동이면 "auto"). */
export function useGenerateRun(templateId: string | null) {
  const job = useGenerateJob();
  const { state } = job;
  const goRef = useRef<HTMLButtonElement>(null);
  const wasRunning = useRef(false);
  // 마지막으로 보낸 요청의 프롬프트·첨부 정보(다시 시도는 같은 요청이라 그대로 맞다).
  const [sent, setSent] = useState<SentRequest | null>(null);

  // 진행이 취소(또는 카드 없는 결과)로 끝나면 포커스를 '시안 만들기'로. 실패는 FailPanel, 카드는 ResultGallery 가 옮긴다. 전환 때만.
  useEffect(() => {
    if (wasRunning.current && (state.phase === "idle" || (state.phase === "done" && !showsCards(state)))) goRef.current?.focus();
    wasRunning.current = state.phase === "running";
  }, [state]);

  const submit = (input: GenerateInput, attachments: ProjectAttachment[]) => {
    setSent({ prompt: input.prompt, attachments });
    job.start({ ...input, templateId, provider: input.provider ?? "auto" });
  };
  return { job, sent, goRef, submit };
}

interface Props {
  run: ReturnType<typeof useGenerateRun>;
  layout: LayoutDeps | null;
  onOpenSettings: () => void;
  onOpen: (projectId: string) => void;
}

/** 오른쪽 위 상태 줄과 진행·실패·결과 묶음. 카드를 그릴 수 없으면(폰트 목록 전) 상태 줄이 결과 문구를 보인다. */
export function JobArea({ run: { job, sent }, layout, onOpenSettings, onOpen }: Props) {
  const { state } = job;
  const cards = showsCards(state) && sent && layout;
  return (
    <>
      <section className={state.phase === "running" || state.phase === "failed" || cards ? styles.vh : styles.state}>
        <p className={styles.empty} data-testid="state" role="status">
          {statusText(state)}
        </p>
      </section>
      {state.phase === "running" && <ProgressPanel state={state} onCancel={job.cancel} />}
      {state.phase === "failed" && <FailPanel state={state} onRetry={job.retry} onOpenSettings={onOpenSettings} />}
      {cards && <ResultGallery result={state} sent={sent} layout={layout} onOpen={onOpen} />}
    </>
  );
}
