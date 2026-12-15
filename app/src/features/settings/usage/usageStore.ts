import { useSyncExternalStore } from "react";
import { asAppError, settings, type AiOverview, type AppError } from "../../../ipc";
import { getAiState, subscribe as subscribeAi } from "../aiStore";
import type { UsageLink } from "./UsagePopup";
import { shownProviders } from "./view";

type Provider = settings.UsageProvider;
type Row = settings.UsageRow;
type Prefs = settings.UsagePrefs;

const MINUTE_MS = 60_000;
const REGULAR_MS = 15 * MINUTE_MS;
/** 창이 다시 활성이 될 때 이보다 오래된 값은 바로 다시 조회한다. */
const RETURN_MS = 5 * MINUTE_MS;
/** 실패한 연결을 다시 묻는 간격. 실제 조회를 쉬는 시간은 백엔드 캐시가 정한다. */
const FAILED_MS = 30_000;
const DEFERRED_MS = 10_000;

/** 상태줄·팝업·설정이 함께 보는 사용량 상태(F13). prefs null = 첫 AI 상태 확인 전. */
export type UsageState = {
  prefs: Prefs | null;
  /** 표시 설정을 저장하는 중. */
  saving: boolean;
  providers: Provider[];
  /** 연결마다 마지막 응답. 없으면 확인 중이다. */
  rows: Partial<Record<Provider, Row>>;
  links: UsageLink[];
  refreshing: boolean;
  now: number;
};

/** 조회 대상 연결 하나. 물을 때마다 새 객체로 바꿔, 늦은 응답은 자기 객체가 아직 맵에 있는지로 가린다. */
type Track = {
  row?: Row;
  asking: boolean;
  /** 새로고침 아이콘을 돌리는 조회. */
  spin: boolean;
  doneAt: number;
  /** 다음 자동 조회. 창이 비활성이라 건너뛰었으면 비어 있고 다시 활성이 될 때 묻는다. */
  timer?: ReturnType<typeof setTimeout>;
};

let state: UsageState = { prefs: null, saving: false, providers: [], rows: {}, links: [], refreshing: false, now: Date.now() };
const listeners = new Set<() => void>();
const tracks = new Map<Provider, Track>();
let overviewPrefs: Prefs | null = null;
let saved: Prefs | null = null;
let draft: Prefs | null = null;
/** 지난 sync 때 OpenRouter 키가 잠겨 있었는지. */
let orLocked = false;
let release: (() => void) | null = null;

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const getUsageState = (): UsageState => state;

export function useUsage(): UsageState {
  return useSyncExternalStore(subscribe, getUsageState);
}

/** `연결됨` 인 CLI 구독과 키가 있는(잠긴 것 포함) OpenRouter. */
const isLinked = (c: settings.ConnRow): c is settings.ConnRow & { id: Provider } =>
  c.id === "openrouter" ? c.direct || c.keyLocked : c.transport === "cli" && c.state === "connected";

const shown = (prefs: Prefs, ov: AiOverview): Provider[] =>
  shownProviders(prefs, new Set(ov.conns.filter(isLinked).map((c) => c.id)));

/** 사용량 페이지 링크: ChatGPT 가 연결됨이면, 그리고 키를 등록한 API 키 연결마다. */
const usageLinks = (ov: AiOverview): UsageLink[] =>
  ov.conns.flatMap((c): UsageLink[] => {
    if (c.id === "chatgpt") return c.state === "connected" ? ["usage"] : [];
    if (c.id !== "anthropic" && c.id !== "openai" && c.id !== "google") return [];
    return c.keyLast4 !== null || c.keyLocked ? [`usage:${c.id}`] : [];
  });

/** 미뤄진 조회에 보관 값도 없으면 아직 확인 중이다. */
const isWaiting = (row: Row): boolean => row.deferred && row.windows.length === 0 && row.error === null;

function publish(): void {
  const { overview } = getAiState();
  const prefs = draft ?? saved;
  const rows: UsageState["rows"] = {};
  tracks.forEach(({ row }, p) => {
    if (row && !isWaiting(row)) rows[p] = row;
  });
  state = {
    prefs,
    saving: draft !== null,
    // 숨김 응답(API 키 로그인)은 보이지만 않고 조회 대상에는 남아 로그인이 바뀌면 다시 보인다.
    providers: overview && prefs ? shown(prefs, overview).filter((p) => !tracks.get(p)?.row?.hidden) : [],
    rows,
    links: overview ? usageLinks(overview) : [],
    refreshing: [...tracks.values()].some((t) => t.spin),
    now: Date.now(),
  };
  listeners.forEach((l) => l());
}

async function ask(provider: Provider, force: boolean): Promise<void> {
  const before = tracks.get(provider);
  clearTimeout(before?.timer);
  // 실패·미룸 뒤의 되묻기는 대개 보관 값만 바로 돌아와 아이콘이 깜빡이므로 돌리지 않는다.
  const again = before?.row !== undefined && (before.row.deferred || before.row.error !== null);
  const track: Track = { row: before?.row, asking: true, spin: force || !again, doneAt: 0 };
  tracks.set(provider, track);
  publish();
  const row = await settings.usage(provider, force).catch((e: unknown): Row => {
    asAppError(e, "settings_usage");
    return { provider, windows: [], plan: null, fetchedAt: null, error: "failed", deferred: false, hidden: false };
  });
  if (tracks.get(provider) !== track) return;
  const delay = row.deferred ? DEFERRED_MS : row.error !== null ? FAILED_MS : REGULAR_MS;
  const timer = setTimeout(() => {
    track.timer = undefined;
    if (row.deferred || document.hasFocus()) void ask(provider, false);
  }, delay);
  Object.assign(track, { row, asking: false, spin: false, doneAt: Date.now(), timer });
  publish();
}

/** 조회 대상을 저장된 설정·연결 상태에 맞춘다. 새로 보일 연결은 바로 묻고, 빠진 연결은 값과 도는 조회를 버린다. */
function sync(): void {
  const { overview } = getAiState();
  // 낙관 갱신·오류 원복은 같은 usage 객체를 다시 실어 오므로, 새 응답일 때만 저장된 값으로 받는다.
  if (overview && overview.usage !== overviewPrefs) saved = overviewPrefs = overview.usage;
  const targets = release && overview && saved ? shown(saved, overview) : [];
  tracks.forEach((track, p) => {
    if (targets.includes(p)) return;
    clearTimeout(track.timer);
    tracks.delete(p);
  });
  // 잠긴 키도 조회 대상이라 잠금이 풀려도 새 대상이 아니다. 백엔드가 그때 OpenRouter 의 옛 값·쉼을 버리므로 1회 다시 묻는다.
  const locked = overview?.conns.some((c) => c.id === "openrouter" && c.keyLocked) ?? false;
  if (orLocked && !locked) refreshUsageOf("openrouter");
  orLocked = locked;
  targets.filter((p) => !tracks.has(p)).forEach((p) => void ask(p, false));
  publish();
}

function onFocus(): void {
  [...tracks].forEach(([p, t]) => {
    if (!t.asking && (t.timer === undefined || Date.now() - t.doneAt > RETURN_MS)) void ask(p, false);
  });
}

/** 자동 조회 시작. 이미 돌고 있으면 아무것도 안 한다. */
export function startUsage(): void {
  if (release) return;
  const unsubscribe = subscribeAi(sync);
  const clock = setInterval(publish, MINUTE_MS);
  window.addEventListener("focus", onFocus);
  release = () => {
    unsubscribe();
    clearInterval(clock);
    window.removeEventListener("focus", onFocus);
  };
  sync();
}

export function stopUsage(): void {
  release?.();
  release = null;
  sync();
}

/** 직접 새로고침: 보일 연결 전부를 쉬는 시간과 무관하게 조회한다. 조회 중이면 무시. */
export function refreshUsage(): void {
  if (state.refreshing) return;
  [...tracks.keys()].forEach((p) => void ask(p, true));
}

/** 시안 생성·수정이 성공한 연결을 1회 다시 묻는다(F13). 토큰 거절 쉼은 백엔드가 성공 이벤트 전에 풀어 force 가 필요 없다.
 * 조회 대상이 아니거나 숨김 응답인 연결은 묻지 않는다. */
export function refreshUsageOf(id: string): void {
  tracks.forEach((t, p) => {
    if (p === id && !t.row?.hidden) void ask(p, false);
  });
}

/** 표시 설정 저장. 먼저 보이고 실패하면 저장된 값으로 되돌린 뒤 오류를 돌려준다. 저장 중이면 무시(화면은 `saving` 동안 끈다). */
export async function setUsage(prefs: Prefs): Promise<AppError | null> {
  if (draft) return null;
  draft = prefs;
  publish();
  try {
    saved = await settings.setUsage(prefs);
    return null;
  } catch (e) {
    return asAppError(e, "settings_set_usage");
  } finally {
    draft = null;
    sync();
  }
}
