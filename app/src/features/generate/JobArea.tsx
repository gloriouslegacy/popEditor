import { useCallback, useEffect, useRef } from "react";
import type { LayoutDeps } from "../../canvas";
import type { ProjectAttachment, Variant } from "../../ipc";
import { format } from "../../ui/messages";
import { FailPanel } from "./FailPanel";
import type { GenerateInput } from "./generateDraft";
import { ProgressPanel } from "./ProgressPanel";
import { ResultEmpty, ResultGallery, resultText, type DoneState, type SentRequest } from "./ResultGallery";
import { useResultList } from "./resultStore";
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

/** 이번 작업이 새 카드 없이 끝났는가(취소·0안). 앞 목록이 보여도 상태 줄로 결과를 알린다(실패는 FailPanel). */
const endedEmpty = (s: JobState) => (s.phase === "idle" && s.cancelled) || (s.phase === "done" && s.designs.length === 0);

/** 시안 비교 목록(시안 배열)을 낸 요청의 프롬프트·첨부 정보. 목록처럼 화면을 떠나도 남는다. */
const sentOf = new WeakMap<Variant[], SentRequest>();

/** 생성 작업 + 마지막으로 보낸 요청 + '시안 만들기' 포커스 복귀. 요청 = 폼 값(고른 연결 id 포함) + templateId. */
export function useGenerateRun(templateId: string | null) {
  // 마지막으로 보낸 요청의 프롬프트·첨부 정보(다시 시도는 같은 요청이라 그대로 맞다).
  const sent = useRef<SentRequest | null>(null);
  const job = useGenerateJob(useCallback((designs: Variant[]) => sent.current && sentOf.set(designs, sent.current), []));
  const { state } = job;
  const goRef = useRef<HTMLButtonElement>(null);
  const wasRunning = useRef(false);

  // 진행이 시작되면(= 취소) 또는 취소·카드 없는 결과로 끝나면(= 시안 만들기) 포커스를 입력 카드 단추로. 실패는 FailPanel, 카드는 ResultGallery 가 옮긴다. 전환 때만.
  useEffect(() => {
    const running = state.phase === "running";
    if (running !== wasRunning.current && state.phase !== "failed" && !showsCards(state)) goRef.current?.focus();
    wasRunning.current = running;
  }, [state]);

  const submit = (input: GenerateInput, attachments: ProjectAttachment[]) => {
    sent.current = { prompt: input.prompt, attachments };
    job.start({ ...input, templateId });
  };
  // 취소는 입력 카드 단추 하나(T21.11). 그 단추는 작업 중 잠기지 않아 요청이 가는 동안 다시 눌러도 한 번만 보낸다.
  const stop = () => {
    if (state.phase === "running" && !state.cancelling) job.cancel();
  };
  return { job, goRef, submit, stop };
}

interface Props {
  run: ReturnType<typeof useGenerateRun>;
  layout: LayoutDeps | null;
  onOpenSettings: () => void;
  onOpen: (projectId: string) => void;
}

/**
 * 오른쪽 위 상태 줄과 진행·실패·결과 묶음. 카드를 그릴 수 없으면(폰트 목록 전) 상태 줄이 결과 문구를 보인다.
 * 결과 묶음은 시안 비교 목록(F19)이라 탭을 오가도·다음 생성이 실패해도 남고, 생성 중에는 보이되 고르기·편집을 잠근다.
 */
export function JobArea({ run: { job }, layout, onOpenSettings, onOpen }: Props) {
  const { state } = job;
  const running = state.phase === "running";
  const list = useResultList();
  const sent = list && sentOf.get(list.designs);
  const cards = list && sent && layout;
  const failed = state.phase === "failed";
  const empty = !list && !running && !failed;
  return (
    <>
      <section className={running || failed || ((cards || empty) && !endedEmpty(state)) ? "vh" : styles.state}>
        <p className={styles.empty} data-testid="state" role="status">
          {statusText(state)}
        </p>
      </section>
      {running && <ProgressPanel state={state} />}
      {failed && <FailPanel state={state} onRetry={job.retry} onOpenSettings={onOpenSettings} />}
      {cards && (
        <fieldset className={styles.lock} disabled={running}>
          <ResultGallery result={list} sent={sent} layout={layout} onOpen={onOpen} focusFirst={showsCards(state)} />
        </fieldset>
      )}
      {empty && <ResultEmpty />}
    </>
  );
}
