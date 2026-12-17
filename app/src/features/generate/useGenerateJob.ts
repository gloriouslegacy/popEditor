import { useCallback, useEffect, useRef, useState } from "react";
import type { Preset } from "../../domain";
import { asAppError, jobs, type GenerateRequest, type JobError, type JobEvent, type JobHandle, type ProviderRef, type Variant } from "../../ipc";
import { formatError } from "../../ui/messages";
import { refreshUsageOf } from "../settings";
import { replace } from "./resultStore";

/** 생성 작업 상태(F6): idle(폼만, cancelled = 방금 취소함) → running → done | failed | idle(취소). */
export type JobState =
  | { phase: "idle"; cancelled: boolean }
  | { phase: "running"; jobId: string | null; provider: ProviderRef | null; startedAt: number | null; retrying: boolean; cancelling: boolean; cancelError: string | null }
  | { phase: "done"; requested: number; provider: ProviderRef; preset: Preset; designs: Variant[] }
  | { phase: "failed"; error: JobError; provider: ProviderRef | null; retryOther: ProviderRef | null };

export type RunningState = Extract<JobState, { phase: "running" }>;
export type FailedState = Extract<JobState, { phase: "failed" }>;

/** 실패 화면 버튼: 다시 시도 · 다른 제공자로 재시도. */
export type RetryKind = "same" | "other";

/** 작업 하나의 구독. 화면 상태와 따로 둔다 — 늦게 온 응답·언마운트 뒤 정리용. `cancelWanted` = 눌렀지만 아직 안 보낸 취소. */
type Live = { jobId: string | null; handle: JobHandle | null; ended: boolean; cancelWanted: boolean };

const RUNNING: RunningState = { phase: "running", jobId: null, provider: null, startedAt: null, retrying: false, cancelling: false, cancelError: null };

const toError = (e: unknown, cmd: string) => asAppError(e, cmd, "generate");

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
      return { phase: "failed", error: ev.error, provider: s.provider, retryOther: ev.retryOther };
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

/** 눌러 둔 취소를 작업 ID 가 있으면 한 번 보낸다 — ID 전에 누른 취소는 ID 가 오는 쪽(응답·started)이 부른다(T21.11). 실패하면 진행 화면에 원인을 두고 다시 누를 수 있게. */
function sendCancel(me: Live, setState: SetState) {
  if (!me.cancelWanted || me.jobId === null) return;
  me.cancelWanted = false;
  jobs.cancel(me.jobId).catch((e: unknown) => {
    const cancelError = formatError(toError(e, "jobs_cancel"));
    setState((s) => (s.phase === "running" ? { ...s, cancelling: false, cancelError } : s));
  });
}

/** 결과 시안 배열을 받는 쪽(시안 비교 목록에 들어가기 직전에 부른다). */
type OnDone = (designs: Variant[]) => void;

/**
 * 작업 `me` 를 시작한다. `live` 가 `me` 가 아니게 되면(화면을 떠남) 늦게 온 이벤트는 버리고 응답을 받는 대로 정리한다.
 * 결과는 시안 비교 목록(F19)에 넘긴다 — 1안 이상일 때만 목록이 바뀐다.
 */
function run(request: GenerateRequest, me: Live, live: { current: Live | null }, setState: SetState, onDone: OnDone) {
  const onEvent = (ev: JobEvent) => {
    if (ev.type === "done") refreshUsageOf(ev.provider.id);
    if (live.current !== me) return;
    if (ev.type === "done") {
      onDone(ev.designs);
      // 진행 중에는 폼이 잠겨 있어 입력칸 첨부 = 보낸 첨부다.
      replace(ev, request.attachments, request.attachments);
    }
    if (ev.type === "started") {
      me.jobId = ev.jobId;
      sendCancel(me, setState);
    }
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
      else {
        setState((s) => (s.phase === "running" ? { ...s, jobId: h.jobId } : s));
        sendCancel(me, setState);
      }
    },
    (e: unknown) => {
      me.ended = true;
      const error = toError(e, "jobs_generate");
      if (live.current === me) setState({ phase: "failed", error, provider: null, retryOther: null });
    },
  );
}

/** 실패 화면 버튼이 보낼 요청(F6): 방금 요청 그대로(모델·강도 유지) / 다른 제공자(모델·강도는 그 제공자 설정값). */
function retryRequest(req: GenerateRequest, s: FailedState, kind: RetryKind): GenerateRequest | null {
  if (kind === "same") return req;
  return s.retryOther && { ...req, provider: s.retryOther.id, choice: undefined };
}

/** 생성 작업 상태 기계. 앱 상태로 저장하지 않는다(화면을 떠나면 사라짐, 결과 목록은 resultStore 에 남음). `onDone` 은 바뀌지 않는 함수로. */
export function useGenerateJob(onDone: OnDone) {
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
    const me: Live = { jobId: null, handle: null, ended: false, cancelWanted: false };
    live.current = me;
    last.current = request;
    setState(RUNNING);
    run(request, me, live, setState, onDone);
  }, [onDone]);

  /** 결과는 그 작업의 `cancelled` 이벤트로 온다(폼으로). 작업 ID 전이어도 곧바로 취소 중으로 두고 ID 가 오면 보낸다. */
  const cancel = useCallback(() => {
    const me = live.current;
    if (!me || me.ended) return;
    setState((s) => (s.phase === "running" ? { ...s, cancelling: true, cancelError: null } : s));
    me.cancelWanted = true;
    sendCancel(me, setState);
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
