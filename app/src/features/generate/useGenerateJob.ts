import { useCallback, useEffect, useRef, useState } from "react";
import type { Preset } from "../../domain";
import { jobs, log, toAppError, type GenerateRequest, type JobError, type JobEvent, type JobHandle, type ProviderRef, type Variant } from "../../ipc";
import { formatError } from "../../ui/messages";

/** 생성 작업 상태(F6): idle(폼만, cancelled = 방금 취소함) → running → done | failed | idle(취소). */
export type JobState =
  | { phase: "idle"; cancelled: boolean }
  | { phase: "running"; jobId: string | null; provider: ProviderRef | null; startedAt: number | null; retrying: boolean; cancelling: boolean; cancelError: string | null }
  | { phase: "done"; requested: number; provider: ProviderRef; preset: Preset; designs: Variant[] }
  | { phase: "failed"; error: JobError; provider: ProviderRef | null; retryOther: ProviderRef | null; retryKey: boolean };

export type RunningState = Extract<JobState, { phase: "running" }>;
export type FailedState = Extract<JobState, { phase: "failed" }>;

/** 실패 화면 버튼: 다시 시도 · 다른 제공자로 재시도 · API 키로 재시도. */
export type RetryKind = "same" | "other" | "key";

/** 작업 하나의 구독. 화면 상태와 따로 둔다 — 늦게 온 응답·언마운트 뒤 정리용. */
type Live = { jobId: string | null; handle: JobHandle | null; ended: boolean };

const RUNNING: RunningState = { phase: "running", jobId: null, provider: null, startedAt: null, retrying: false, cancelling: false, cancelError: null };

/** 백엔드 오류는 백엔드가 이미 남긴다. AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1). */
function toError(e: unknown, cmd: string) {
  const err = toAppError(e, cmd);
  if (err !== e) log.error(`generate ${cmd} E_IPC`);
  return err;
}

function next(s: JobState, ev: JobEvent, now: number): JobState {
  if (s.phase !== "running") return s;
  switch (ev.type) {
    case "started":
      return { ...s, jobId: ev.jobId, provider: ev.provider, startedAt: now };
    case "retrying":
      return { ...s, retrying: true };
    case "done":
      return { phase: "done", requested: ev.requested, provider: ev.provider, preset: ev.preset, designs: ev.designs };
    case "failed":
      return { phase: "failed", error: ev.error, provider: s.provider, retryOther: ev.retryOther, retryKey: ev.retryKey };
    case "cancelled":
      return { phase: "idle", cancelled: true };
  }
}

/** 화면을 떠난 작업: 구독을 끊고 아직 안 끝났으면 멈춘다(s4-structure §6 임시분). 결과를 보일 곳이 없어 실패는 로그만. */
function drop(me: Live) {
  me.handle?.unsubscribe();
  if (me.ended || me.jobId === null) return;
  me.ended = true;
  jobs.cancel(me.jobId).catch((e: unknown) => toError(e, "jobs_cancel"));
}

type SetState = (update: JobState | ((s: JobState) => JobState)) => void;

/** 작업 `me` 를 시작한다. `live` 가 `me` 가 아니게 되면(화면을 떠남) 늦게 온 이벤트는 버리고 응답을 받는 대로 정리한다. */
function run(request: GenerateRequest, me: Live, live: { current: Live | null }, setState: SetState) {
  const onEvent = (ev: JobEvent) => {
    if (live.current !== me) return;
    if (ev.type === "started") me.jobId = ev.jobId;
    if (ev.type === "done" || ev.type === "failed" || ev.type === "cancelled") {
      me.ended = true;
      me.handle?.unsubscribe();
    }
    const now = Date.now();
    setState((s) => next(s, ev, now));
  };
  jobs.generate(request, onEvent).then(
    (h) => {
      me.handle = h;
      me.jobId = h.jobId;
      if (me.ended) h.unsubscribe();
      else if (live.current !== me) drop(me);
      else setState((s) => (s.phase === "running" ? { ...s, jobId: h.jobId } : s));
    },
    (e: unknown) => {
      me.ended = true;
      const error = toError(e, "jobs_generate");
      if (live.current === me) setState({ phase: "failed", error, provider: null, retryOther: null, retryKey: false });
    },
  );
}

/** 실패 화면 버튼이 보낼 요청: 방금 요청(API 키 일회 전환은 뺌) / 다른 제공자(API 키 방식 아님, 모델·강도는 그 제공자 설정값) / 실패한 제공자를 그 요청만 API 키로(F6, 설정은 안 바꿈).
 * 다른 제공자 말고는 이번 요청의 모델·강도(choice)를 유지한다. */
function retryRequest(req: GenerateRequest, s: FailedState, kind: RetryKind): GenerateRequest | null {
  if (kind === "same") return { ...req, authOverride: undefined };
  if (kind === "other") return s.retryOther && { ...req, provider: s.retryOther.id, authOverride: undefined, choice: undefined };
  return s.provider && { ...req, provider: s.provider.id, authOverride: "apiKey" };
}

/** 생성 작업 상태 기계. 앱 상태로 저장하지 않는다(화면을 떠나면 사라짐). */
export function useGenerateJob() {
  const [state, setState] = useState<JobState>({ phase: "idle", cancelled: false });
  const live = useRef<Live | null>(null);
  const last = useRef<GenerateRequest | null>(null);

  useEffect(
    () => () => {
      const me = live.current;
      live.current = null;
      if (me) drop(me);
    },
    [],
  );

  const start = useCallback((request: GenerateRequest) => {
    if (live.current && !live.current.ended) return;
    const me: Live = { jobId: null, handle: null, ended: false };
    live.current = me;
    last.current = request;
    setState(RUNNING);
    run(request, me, live, setState);
  }, []);

  /** 결과는 그 작업의 `cancelled` 이벤트로 온다(폼으로). 요청이 실패하면 진행 화면에 원인을 두고 다시 누를 수 있게. */
  const cancel = useCallback(() => {
    const me = live.current;
    if (!me || me.ended || me.jobId === null) return;
    setState((s) => (s.phase === "running" ? { ...s, cancelling: true, cancelError: null } : s));
    jobs.cancel(me.jobId).catch((e: unknown) => {
      const cancelError = formatError(toError(e, "jobs_cancel"));
      setState((s) => (s.phase === "running" ? { ...s, cancelling: false, cancelError } : s));
    });
  }, []);

  const retry = useCallback(
    (kind: RetryKind) => {
      const req = last.current && state.phase === "failed" ? retryRequest(last.current, state, kind) : null;
      if (req) start(req);
    },
    [state, start],
  );

  return { state, start, cancel, retry };
}
