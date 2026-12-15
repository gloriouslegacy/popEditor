import { useCallback, useEffect, useRef, useState, type ComponentProps } from "react";
import type { Design, DesignChange, Preset } from "../../domain";
import { asAppError, jobs, projects, type AppError, type JobHandle, type ProviderRef } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import type { FailPanel } from "../generate";
import { refreshUsageOf } from "../settings";
import { clip, summarize } from "./summary";

type FailProps = ComponentProps<typeof FailPanel>;
type RetryKind = Parameters<FailProps["onRetry"]>[0];
/** 성공 기록(백엔드 `EditRecord` ok). 시안 교체와 함께 부르는 쪽이 `projects.recordEdit` 로 남긴다. */
export type OkRecord = Extract<projects.EditRecord, { result: "ok" }>;

/** 도착한 수정 결과(확인 필요 동안 보관). */
export type EditResult = { provider: ProviderRef; after: Design; changes: DesignChange[]; skipped: number };

/** AI 수정 상태(F7): idle(partial = 방금 성공에 건너뛴 변경 있음) → running → applying | confirm(직접 편집 있음) | failed | idle(취소). */
export type EditJobState =
  | { phase: "idle"; partial: boolean }
  | { phase: "running"; jobId: string | null; startedAt: number; cancelling: boolean; cancelError: string | null }
  | { phase: "confirm"; result: EditResult }
  | { phase: "applying" }
  | FailProps["state"];

export type EditJobOptions = {
  projectId: string;
  preset: Preset;
  /** 지금 편집 중 시안·rev·선택(보낼 때 찍고, 결과가 오면 rev 로 직접 편집 여부를 본다). */
  design: Design;
  rev: number;
  selected: string | null;
  /** 결과 적용 = 시안 교체 + `projects.recordEdit(record)`(autosave.run 안에서). 실패면 reject — 실패 화면으로 간다. */
  onApply: (after: Design, record: OkRecord) => Promise<void>;
  /** 훅이 남긴 기록(실패·취소·적용 안 함·변경 없음)이 저장됨(error 없음) — 대화 기록을 다시 읽을 때. 저장 실패면 error. */
  onRecorded?: (error?: AppError) => void;
};

/** 작업 하나. 화면 상태와 따로 둔다 — 늦게 온 응답·이탈 뒤 정리용. `pending` = 확인 필요로 보관 중인 결과. */
type Live = {
  projectId: string; jobId: string | null; handle: JobHandle | null; ended: boolean; provider: ProviderRef | null;
  user: string; before: Design; rev: number; pending: EditResult | null;
};
type SetState = (update: EditJobState | ((s: EditJobState) => EditJobState)) => void;
/** `clearInput` = 결과가 왔을 때 입력 문장과 스킬 칩을 함께 비움(실패·취소·적용 안 함이면 둘 다 남김, F15). */
type Ctx = { live: { current: Live | null }; opts: { current: EditJobOptions }; setState: SetState; clearInput: () => void };

const IDLE: EditJobState = { phase: "idle", partial: false };
const toError = (e: unknown, cmd: string) => asAppError(e, cmd, "editor");

/** 기다리지 않고 남긴다. 실패는 백엔드 종단(또는 asAppError 의 E_IPC)이 이미 로그 — 화면 결과는 그대로, done 에 원인만. */
function record(me: Live, rec: projects.EditRecord, done?: EditJobOptions["onRecorded"]) {
  projects.recordEdit(me.projectId, rec).then(
    (meta) => meta && done?.(),
    (e: unknown) => done?.(toError(e, "projects_record_edit")),
  );
}

/** 실패·취소 기록은 AI 가 실행된 뒤(started 받음)만 — 실행 전 거부는 기록하지 않는다(spec F7). */
function recordFailed(me: Live, code: string, message: string, done?: EditJobOptions["onRecorded"]) {
  if (me.provider) record(me, { user: me.user, provider: me.provider, result: "failed", code, message: clip(message) }, done);
}

/** 덮어쓰기 "아니오"·확인 대기 중 이탈: 보관한 결과를 버리고 `notApplied`(기다리지 않음). */
function discard(me: Live, res: EditResult, done?: EditJobOptions["onRecorded"]) {
  me.pending = null;
  record(me, { user: me.user, provider: res.provider, result: "notApplied" }, done);
}

/** 화면을 떠난 작업: 구독을 끊고, 확인 대기면 `notApplied`, 아직 안 끝났으면 멈추고 취소를 기록한다(모두 기다리지 않음). */
function drop(me: Live) {
  me.handle?.unsubscribe();
  if (me.pending) discard(me, me.pending);
  if (me.ended || me.jobId === null) return;
  me.ended = true;
  jobs.cancel(me.jobId).catch((e: unknown) => toError(e, "jobs_cancel"));
  recordFailed(me, "E_CANCELLED", format("E_CANCELLED"));
}

function apply(c: Ctx, me: Live, res: EditResult, before: Design) {
  const summary = summarize(res.changes, me.before, res.after);
  const rec: OkRecord = { user: me.user, provider: res.provider, result: "ok", before, after: res.after, summary };
  c.setState({ phase: "applying" });
  c.opts.current.onApply(res.after, rec).then(
    () => {
      if (c.live.current !== me) return;
      c.clearInput();
      c.setState({ phase: "idle", partial: res.skipped > 0 });
    },
    (e: unknown) => {
      const error = toError(e, "projects_record_edit");
      if (c.live.current === me) c.setState({ phase: "failed", error, provider: res.provider, retryOther: null });
    },
  );
}

/** 결과 도착: 변경 0 = 적용 없이 `변경 없음` 기록(before = after = 지금 시안, undo 그대로) / 직접 편집 있음 = 확인 필요 / 그 밖 = 적용. */
function arrive(c: Ctx, me: Live, res: EditResult) {
  const { design, rev, onRecorded } = c.opts.current;
  if (res.changes.length > 0) {
    if (rev === me.rev) apply(c, me, res, me.before);
    else {
      me.pending = res;
      c.setState({ phase: "confirm", result: res });
    }
    return;
  }
  const summary = summarize([], design, design);
  record(me, { user: me.user, provider: res.provider, result: "ok", before: design, after: design, summary }, onRecorded);
  c.clearInput();
  c.setState({ phase: "idle", partial: res.skipped > 0 });
}

function run(c: Ctx, me: Live, request: jobs.EditRequest) {
  const onEvent = (ev: jobs.EditEvent) => {
    if (me.ended) return;
    if (ev.type === "edited") refreshUsageOf(ev.provider.id);
    if (ev.type === "started") Object.assign(me, { jobId: ev.jobId, provider: ev.provider });
    if (ev.type === "edited" || ev.type === "failed" || ev.type === "cancelled") {
      me.ended = true;
      me.handle?.unsubscribe();
    }
    if (c.live.current !== me) return;
    const done = c.opts.current.onRecorded;
    if (ev.type === "started") c.setState((s) => (s.phase === "running" ? { ...s, jobId: ev.jobId } : s));
    else if (ev.type === "edited") arrive(c, me, { provider: ev.provider, after: ev.design, changes: ev.changes, skipped: ev.skipped });
    else if (ev.type === "failed") {
      recordFailed(me, ev.error.code, format(ev.error.code, ev.error.params), done);
      c.setState({ phase: "failed", error: ev.error, provider: me.provider, retryOther: ev.retryOther });
    } else if (ev.type === "cancelled") {
      recordFailed(me, "E_CANCELLED", format("E_CANCELLED"), done);
      c.setState(IDLE);
    }
  };
  jobs.edit(request, onEvent).then(
    (h) => {
      Object.assign(me, { handle: h, jobId: h.jobId });
      if (me.ended) h.unsubscribe();
      else if (c.live.current !== me) drop(me);
      else c.setState((s) => (s.phase === "running" ? { ...s, jobId: h.jobId } : s));
    },
    (e: unknown) => {
      me.ended = true;
      const error = toError(e, "jobs_edit");
      if (c.live.current === me) c.setState({ phase: "failed", error, provider: null, retryOther: null });
    },
  );
}

/** 화면 이탈(언마운트): 이후 이벤트는 버리고 진행 중이면 `drop`. */
function leave(live: Ctx["live"]) {
  const me = live.current;
  live.current = null;
  if (me) drop(me);
}

/** 결과는 그 작업의 `cancelled` 이벤트로 온다. 요청이 실패하면 진행 칸에 원인을 두고 다시 누를 수 있게. */
function cancelJob(c: Ctx) {
  const me = c.live.current;
  if (!me || me.ended || me.jobId === null) return;
  c.setState((s) => (s.phase === "running" ? { ...s, cancelling: true, cancelError: null } : s));
  jobs.cancel(me.jobId).catch((e: unknown) => {
    const cancelError = formatError(toError(e, "jobs_cancel"));
    c.setState((s) => (s.phase === "running" ? { ...s, cancelling: false, cancelError } : s));
  });
}

/** 덮어쓰기 확인: 예 = 지금 시안(직접 편집 포함)을 되돌리기 대상으로 적용(M1) / 아니오 = 결과 버림 + `notApplied`(문장 유지). */
function decide(c: Ctx, res: EditResult, yes: boolean) {
  const me = c.live.current;
  if (!me) return;
  if (!yes) {
    discard(me, res, c.opts.current.onRecorded);
    return c.setState(IDLE);
  }
  me.pending = null;
  apply(c, me, res, c.opts.current.design);
}

/** 보낸 시각부터 센 경과 초, 진행 중에만 1초마다 갱신. */
function useElapsed(startedAt: number | null): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (startedAt === null) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [startedAt]);
  return startedAt === null ? 0 : Math.max(0, Math.floor((now - startedAt) / 1000));
}

/** 편집기 AI 수정 상태 기계(F7). ChatPane 의 text·onText·chips·onChips·busy·elapsed·fail·onSend·onCancel·onRetry 를 채운다. 앱 상태로 저장하지 않는다. */
export function useEditJob(o: EditJobOptions) {
  const [state, setState] = useState<EditJobState>(IDLE);
  const [text, setText] = useState("");
  const [chips, setChips] = useState<string[]>([]);
  const opts = useRef(o);
  const live = useRef<Live | null>(null);
  const last = useRef<{ text: string; provider: string; choice: jobs.GenerateChoice | null; skills: string[] } | null>(null);
  const [ctx] = useState<Ctx>(() => ({
    live,
    opts,
    setState,
    clearInput: () => {
      setText("");
      setChips([]);
    },
  }));
  useEffect(() => {
    opts.current = o;
  });
  useEffect(() => () => leave(live), []);
  const elapsed = useElapsed(state.phase === "running" ? state.startedAt : null);
  const busy = state.phase === "running" || state.phase === "applying" || state.phase === "confirm";
  /** 보내기(앞뒤 공백 뺀 문장·제공자 id·이번 요청만의 모델·강도, 없으면 요청에 choice 없음). 스킬은 지금 칩, 없으면 요청에 skills 없음. */
  const send = useCallback(
    (message: string, provider: string, choice?: jobs.GenerateChoice | null, skills: string[] = chips) => {
      if (busy) return;
      const { projectId, preset, design, rev, selected } = opts.current;
      const me: Live = { projectId, jobId: null, handle: null, ended: false, provider: null, user: message, before: design, rev, pending: null };
      live.current = me;
      last.current = { text: message, provider, choice: choice ?? null, skills };
      setState({ phase: "running", jobId: null, startedAt: Date.now(), cancelling: false, cancelError: null });
      run(ctx, me, { projectId, preset, design, message, selected, provider, ...(choice && { choice }), ...(skills.length > 0 && { skills }) });
    },
    [busy, ctx, chips],
  );
  const cancel = useCallback(() => cancelJob(ctx), [ctx]);
  /** 실패 버튼: 같은 문장·같은 칩으로 다시(choice 유지) / 다른 제공자(choice 없음, 칩 같음). 시안·선택은 지금 값. */
  const retry = useCallback(
    (kind: RetryKind) => {
      const prev = last.current;
      if (!prev || state.phase !== "failed") return;
      if (kind === "same") send(prev.text, prev.provider, prev.choice, prev.skills);
      else if (kind === "other" && state.retryOther) send(prev.text, state.retryOther.id, null, prev.skills);
    },
    [state, send],
  );
  const confirm = useCallback(
    (yes: boolean) => {
      if (state.phase === "confirm") decide(ctx, state.result, yes);
    },
    [state, ctx],
  );
  const fail = state.phase === "failed" ? state : null;
  return { state, text, setText, chips, setChips, busy, elapsed, fail, send, cancel, retry, confirm };
}
