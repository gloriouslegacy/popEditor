import type { settings } from "../../../ipc";
import { format } from "../../../ui/messages";

type Provider = settings.UsageProvider;
type Row = settings.UsageRow;
type Window = settings.UsageWindow;
type Prefs = settings.UsagePrefs;

/** 값이 같거나 없을 때의 표시 순서. */
const PROVIDERS: readonly Provider[] = ["claude", "codex", "agy", "openrouter"];
const WARN = 80;
const BAD = 90;
const MINUTE_MS = 60_000;

const CONN_KEY: Record<Provider, string> = {
  claude: "L_CONN_CLAUDE",
  codex: "L_CONN_CODEX",
  agy: "L_CONN_AGY",
  openrouter: "L_CONN_OPENROUTER",
};

/**
 * 상태줄·팝업에 보일 연결(F13 숨김 규칙).
 * `linked` = `연결됨` 이고 이 앱에서 쓰는 구독 연결 + 키가 있는(잠긴 것 포함) OpenRouter.
 */
export function shownProviders(prefs: Prefs, linked: ReadonlySet<Provider>): Provider[] {
  return PROVIDERS.filter(
    (p) => linked.has(p) && !prefs.usageHidden.includes(p) && (prefs.subUsage || p === "openrouter"),
  );
}

/** 묶음 앞 글자. null 이면 묶음 전체를 숨긴다. 연결 없이 링크만 있으면 늘 `사용`. */
export function groupLabel(chipCount: number, linkCount: number, prefs: Prefs): string | null {
  if (chipCount === 0 && linkCount === 0) return null;
  return format(chipCount > 0 && prefs.usageDisplay === "remaining" ? "L_AI_USAGE_LEFT" : "L_AI_USAGE_USED");
}

export type Level = "normal" | "warn" | "bad";

/** 막대·% 색 단계. 남은 % 로 보일 때도 사용 % 정수로 정한다. */
export function usageLevel(used: number): Level {
  return used >= BAD ? "bad" : used >= WARN ? "warn" : "normal";
}

/** 화면에 보이는 정수 %. 사용 % 를 먼저 반올림해야 사용·남은 값의 합이 늘 100 이다. */
function shownPercent(usedPercent: number, prefs: Prefs): number {
  const used = Math.round(usedPercent);
  return prefs.usageDisplay === "remaining" ? 100 - used : used;
}

function liveWindows(row: Row, now: number): Window[] {
  return row.windows.filter((w) => w.resetsAt === null || Date.parse(w.resetsAt) > now);
}

function windowLabel(w: Window): string {
  switch (w.kind) {
    case "fiveHour":
      return format("L_AI_USAGE_WIN_FIVE_HOUR");
    case "weekly":
      return format("L_AI_USAGE_WIN_WEEKLY");
    case "modelWeekly":
      return format("L_AI_USAGE_WIN_MODEL_WEEKLY", { model: w.model });
    case "freeToday":
      return format("L_AI_USAGE_WIN_FREE_TODAY", { used: w.used, limit: w.limit });
  }
}

/** `wait` 첫 조회 중, `none` 값 없음, `stale` 옛 값(경고 표시), `ok` 새 값. */
export type Chip = {
  provider: Provider;
  state: "wait" | "none" | "stale" | "ok";
  text: string;
  /** 마우스·화면 읽기 이름. */
  name: string;
  /** 가장 많이 쓴 창의 사용 % 정수. 값이 없으면 null. */
  used: number | null;
};

function toChip(provider: Provider, row: Row | undefined, prefs: Prefs, now: number): Chip {
  const name = format(CONN_KEY[provider]);
  if (!row) {
    return { provider, state: "wait", text: format("L_AI_USAGE_WAIT"), name: format("L_AI_USAGE_NAME_WAIT", { name }), used: null };
  }
  const windows = liveWindows(row, now).filter((w) => w.kind !== "modelWeekly");
  if (windows.length === 0) {
    return { provider, state: "none", text: format("L_AI_USAGE_NONE"), name: format("L_AI_USAGE_NAME_NONE", { name }), used: null };
  }
  const top = Math.max(...windows.map((w) => w.usedPercent));
  const percent = (usedPercent: number) => format("L_AI_USAGE_PERCENT", { n: shownPercent(usedPercent, prefs) });
  const text =
    prefs.usageFormat === "verbose" && provider !== "openrouter"
      ? windows.map((w) => `${windowLabel(w)} ${percent(w.usedPercent)}`).join(" · ")
      : percent(top);
  const fresh = format(prefs.usageDisplay === "remaining" ? "L_AI_USAGE_NAME_LEFT" : "L_AI_USAGE_NAME_USED", { name, value: text });
  const stale = row.error !== null;
  return {
    provider,
    state: stale ? "stale" : "ok",
    text,
    name: stale ? format("L_AI_USAGE_NAME_STALE", { name: fresh }) : fresh,
    used: Math.round(top),
  };
}

/** 상태줄 칩. 많이 쓴 순서, 값 없는 연결은 뒤. `rows` 에 없는 연결은 첫 조회 중이다. */
export function usageChips(
  providers: readonly Provider[],
  rows: Partial<Record<Provider, Row>>,
  prefs: Prefs,
  now: number,
): Chip[] {
  return providers.map((p) => toChip(p, rows[p], prefs, now)).sort((a, b) => (b.used ?? -1) - (a.used ?? -1));
}

/**
 * 좁은 자리에 남길 앞쪽 칩 수. 뒤(덜 쓴 연결)부터 하나씩 `+<n>` 하나로 접는다(0 이면 모두 접음).
 * `widths` 는 `usageChips` 순서의 칩 폭(간격 포함), `moreWidth` 는 `+<n>` 폭.
 */
export function keptChips(widths: readonly number[], moreWidth: number, room: number): number {
  for (let n = widths.length; n > 0; n--) {
    const more = n < widths.length ? moreWidth : 0;
    if (widths.slice(0, n).reduce((sum, w) => sum + w, more) <= room) return n;
  }
  return 0;
}

/** 1분 미만이면 null(부르는 쪽이 `방금`·`곧` 문구를 고른다). */
function spanText(ms: number): string | null {
  const total = Math.floor(ms / MINUTE_MS);
  if (total < 1) return null;
  const m = total % 60;
  const hours = Math.floor(total / 60);
  if (hours < 1) return format("L_AI_USAGE_SPAN_MIN", { m });
  if (hours < 24) return format("L_AI_USAGE_SPAN_HOUR", { h: hours, m });
  return format("L_AI_USAGE_SPAN_DAY", { d: Math.floor(hours / 24), h: hours % 24 });
}

export function resetText(resetsAt: string, now: number): string {
  const span = spanText(Date.parse(resetsAt) - now);
  return span === null ? format("L_AI_USAGE_RESET_SOON") : format("L_AI_USAGE_RESET", { span });
}

export function agoText(fetchedAt: string, now: number): string {
  const span = spanText(now - Date.parse(fetchedAt));
  return span === null ? format("L_AI_USAGE_AGO_NOW") : format("L_AI_USAGE_AGO", { span });
}

/** 팝업 실패 문구 키. 이유가 따로 없는 실패는 옛 값이 보이는지로 나눈다. */
export function failureKey(provider: Provider, error: Row["error"], hasValue: boolean): string {
  if (error === "denied" && provider === "codex") return "L_AI_USAGE_CODEX_DENIED";
  if (error === "outdated") return "L_AI_USAGE_AGY_OUTDATED";
  if (error === "keyLocked") return "L_AI_STATUS_KEY_LOCKED";
  return hasValue ? "L_AI_USAGE_STALE" : "L_AI_USAGE_FAILED";
}

export type PopupWindow = {
  label: string;
  /** 막대 길이 %(남은 % 표시면 남은 양). */
  bar: number;
  text: string;
  level: Level;
  reset: string | null;
};

/** 팝업의 연결 한 칸. `warn` 이면 `note` 앞에 경고 표시. */
export type PopupEntry = { windows: PopupWindow[]; note: string; warn: boolean };

export function popupEntry(provider: Provider, row: Row | undefined, prefs: Prefs, now: number): PopupEntry {
  if (!row) return { windows: [], note: format("L_AI_USAGE_CHECKING"), warn: false };
  const live = liveWindows(row, now);
  const windows = live.map((w): PopupWindow => {
    const bar = shownPercent(w.usedPercent, prefs);
    return {
      label: windowLabel(w),
      bar,
      text: format(prefs.usageDisplay === "remaining" ? "L_AI_USAGE_PERCENT_LEFT" : "L_AI_USAGE_PERCENT", { n: bar }),
      level: usageLevel(Math.round(w.usedPercent)),
      reset: w.resetsAt === null ? null : resetText(w.resetsAt, now),
    };
  });
  const hasValue = live.length > 0;
  const warn = row.error !== null || !hasValue;
  const notes: string[] = [];
  if (hasValue && row.fetchedAt !== null) notes.push(agoText(row.fetchedAt, now));
  if (warn) notes.push(format(failureKey(provider, row.error, hasValue)));
  return { windows, note: notes.join(" · "), warn };
}
