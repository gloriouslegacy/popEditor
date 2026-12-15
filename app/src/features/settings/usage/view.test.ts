import { describe, expect, it } from "vitest";
import type { settings } from "../../../ipc";
import { format } from "../../../ui/messages";
import {
  agoText,
  failureKey,
  groupLabel,
  keptChips,
  popupEntry,
  resetText,
  shownProviders,
  usageChips,
  usageLevel,
} from "./view";

type Provider = settings.UsageProvider;
type Row = settings.UsageRow;
type Window = settings.UsageWindow;

const NOW = Date.parse("2026-12-14T12:00:00Z");
const MIN = 60_000;
const at = (minutes: number) => new Date(NOW + minutes * MIN).toISOString();

const NO_COUNT = { model: null, used: null, limit: null } as const;
const five = (usedPercent: number, resetsAt: string | null = at(215)): Window => ({ kind: "fiveHour", usedPercent, resetsAt, ...NO_COUNT });
const week = (usedPercent: number, resetsAt: string | null = at(275)): Window => ({ kind: "weekly", usedPercent, resetsAt, ...NO_COUNT });
const opus = (usedPercent: number): Window => ({ kind: "modelWeekly", usedPercent, resetsAt: at(275), ...NO_COUNT, model: "Opus" });
const free = (used: number, limit: number): Window => ({
  kind: "freeToday",
  usedPercent: (used / limit) * 100,
  resetsAt: at(1120),
  model: null,
  used,
  limit,
});
const row = (provider: Provider, windows: Window[], error: Row["error"] = null): Row => ({
  provider,
  windows,
  plan: null,
  fetchedAt: at(-10),
  error,
  deferred: false,
  hidden: false,
});

const PREFS: settings.UsagePrefs = { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] };
const REMAINING: settings.UsagePrefs = { ...PREFS, usageDisplay: "remaining" };
const VERBOSE: settings.UsagePrefs = { ...PREFS, usageFormat: "verbose" };
const ALL: Provider[] = ["claude", "codex", "agy", "openrouter"];

const CLAUDE = row("claude", [five(9), week(92), opus(99)]);
const chipOf = (r: Row, prefs = PREFS) => usageChips([r.provider], { [r.provider]: r }, prefs, NOW)[0];

describe("T13.1 보일 연결과 묶음 글자", () => {
  it("연결되지 않은 연결과 표시를 끈 연결은 뺀다", () => {
    expect(shownProviders(PREFS, new Set(ALL))).toEqual(ALL);
    expect(shownProviders(PREFS, new Set<Provider>(["openrouter", "claude"]))).toEqual(["claude", "openrouter"]);
    expect(shownProviders({ ...PREFS, usageHidden: ["claude", "openrouter"] }, new Set(ALL))).toEqual(["codex", "agy"]);
  });

  it("구독 사용량 조회를 끄면 OpenRouter 만 남는다", () => {
    expect(shownProviders({ ...PREFS, subUsage: false }, new Set(ALL))).toEqual(["openrouter"]);
  });

  it("연결도 링크도 없으면 숨기고, 링크만 있으면 남은 % 표시여도 `사용`", () => {
    expect(groupLabel(0, 0, PREFS)).toBeNull();
    expect(groupLabel(0, 1, REMAINING)).toBe("사용");
    expect(groupLabel(1, 0, PREFS)).toBe("사용");
    expect(groupLabel(1, 0, REMAINING)).toBe("남음");
  });
});

describe("T13.1 상태줄 칩", () => {
  it("명세 예시 — Claude 92%, OpenRouter 40% 순서", () => {
    const chips = usageChips(["openrouter", "claude"], { claude: CLAUDE, openrouter: row("openrouter", [free(20, 50)]) }, PREFS, NOW);
    expect(chips.map((c) => [c.provider, c.text, c.state, c.name])).toEqual([
      ["claude", "92%", "ok", "Claude 92% 사용"],
      ["openrouter", "40%", "ok", "OpenRouter 40% 사용"],
    ]);
  });

  it("5시간이 더 많으면 5시간 값, 모델별 주간은 넣지 않는다", () => {
    expect(chipOf(row("codex", [five(84), week(46)]))).toMatchObject({ text: "84%", used: 84 });
    expect(chipOf(row("claude", [opus(71)]))).toMatchObject({ state: "none", text: "--", used: null });
  });

  it("자세히는 창마다, OpenRouter 는 % 만", () => {
    expect(chipOf(CLAUDE, VERBOSE)).toMatchObject({ text: "5시간 9% · 주간 92%", name: "Claude 5시간 9% · 주간 92% 사용" });
    expect(chipOf(row("openrouter", [free(20, 50)]), VERBOSE).text).toBe("40%");
  });

  it("남은 % 는 반올림한 사용 % 를 100 에서 뺀다", () => {
    const half = row("claude", [week(10.5)]);
    expect(chipOf(half).text).toBe("11%");
    expect(chipOf(half, REMAINING)).toMatchObject({ text: "89%", name: "Claude 89% 남음", used: 11 });
    expect(chipOf(CLAUDE, { ...REMAINING, usageFormat: "verbose" }).text).toBe("5시간 91% · 주간 8%");
  });

  it("많이 쓴 순서로 놓고 값 없는 연결은 사용 0% 보다도 뒤", () => {
    const rows = { claude: row("claude", [], "failed"), agy: row("agy", [week(0)]), openrouter: row("openrouter", [free(30, 50)]) };
    for (const prefs of [PREFS, REMAINING]) {
      expect(usageChips(ALL, rows, prefs, NOW).map((c) => c.provider)).toEqual(["openrouter", "agy", "claude", "codex"]);
    }
  });

  it("첫 조회 중 ···, 실패 + 값 없음 --, 실패 + 옛 값은 값과 경고 상태", () => {
    expect(usageChips(["claude"], {}, PREFS, NOW)[0]).toMatchObject({ state: "wait", text: "···", name: "Claude 사용량 확인 중" });
    expect(chipOf(row("claude", [], "failed"))).toMatchObject({ state: "none", text: "--", name: "Claude 사용량 없음" });
    expect(chipOf({ ...CLAUDE, error: "failed" })).toMatchObject({ state: "stale", text: "92%", name: "Claude 92% 사용, 새로 읽지 못함" });
  });

  it("초기화 시각이 지난 창은 빼고 센다", () => {
    expect(chipOf(row("claude", [five(95, at(0)), week(30)]))).toMatchObject({ text: "30%" });
    expect(chipOf(row("claude", [five(95, at(-1))], "limited"))).toMatchObject({ state: "none" });
    expect(chipOf(row("claude", [five(95, null)]))).toMatchObject({ text: "95%" });
  });
});

describe("usageLevel", () => {
  it.each([
    [79, "normal"],
    [80, "warn"],
    [89, "warn"],
    [90, "bad"],
  ])("사용 %i → %s", (used, level) => {
    expect(usageLevel(used)).toBe(level);
  });
});

describe("T13.9 좁은 창 접기", () => {
  it.each([
    [200, 4],
    [199, 3],
    [169, 2],
    [119, 1],
    [69, 0],
  ])("폭 50 칩 4개·`+n` 20, 자리 %i → 앞쪽 %i개를 남기고 뒤부터 하나씩 접는다", (room, kept) => {
    expect(keptChips([50, 50, 50, 50], 20, room)).toBe(kept);
  });

  it("칩마다 폭이 다르면 뒤쪽(덜 쓴) 칩의 폭부터 뺀다", () => {
    expect(keptChips([90, 30], 20, 110)).toBe(1);
    expect(keptChips([90, 30], 20, 109)).toBe(0);
  });

  it("80% 이상도 예외 없이 덜 쓴 것부터 하나씩 접는다", () => {
    const rows = { claude: row("claude", [week(92)]), codex: row("codex", [week(85)]), agy: row("agy", [week(81)]) };
    const chips = usageChips(["agy", "codex", "claude"], rows, PREFS, NOW);
    const kept = keptChips(chips.map(() => 50), 20, 119);
    expect(chips.slice(0, kept).map((c) => c.provider)).toEqual(["claude"]);
  });
});

describe("시간 글자", () => {
  it.each([
    [0.9, "곧 초기화", "방금 갱신"],
    [1, "1분 뒤 초기화", "1분 전 갱신"],
    [59.9, "59분 뒤 초기화", "59분 전 갱신"],
    [60, "1시간 0분 뒤 초기화", "1시간 0분 전 갱신"],
    [275, "4시간 35분 뒤 초기화", "4시간 35분 전 갱신"],
    [1440, "1일 0시간 뒤 초기화", "1일 0시간 전 갱신"],
    [3240, "2일 6시간 뒤 초기화", "2일 6시간 전 갱신"],
  ])("%f분", (minutes, reset, ago) => {
    expect(resetText(at(minutes), NOW)).toBe(reset);
    expect(agoText(at(-minutes), NOW)).toBe(ago);
  });
});

describe("팝업", () => {
  it("창마다 이름·막대·%·색·초기화, 아래 갱신 시각", () => {
    expect(popupEntry("claude", CLAUDE, PREFS, NOW)).toEqual({
      windows: [
        { label: "5시간", bar: 9, text: "9%", level: "normal", reset: "3시간 35분 뒤 초기화" },
        { label: "주간", bar: 92, text: "92%", level: "bad", reset: "4시간 35분 뒤 초기화" },
        { label: "주간(Opus)", bar: 99, text: "99%", level: "bad", reset: "4시간 35분 뒤 초기화" },
      ],
      note: "10분 전 갱신",
      warn: false,
    });
    expect(popupEntry("openrouter", row("openrouter", [free(20, 50)]), PREFS, NOW).windows[0].label).toBe("오늘 무료 요청 20/50");
  });

  it("남은 % 는 막대·숫자도 남은 양, 색은 반올림한 사용 % 기준", () => {
    const { windows } = popupEntry("claude", row("claude", [five(79.5, null), week(79.4)]), REMAINING, NOW);
    expect(windows[0]).toEqual({ label: "5시간", bar: 20, text: "남음 20%", level: "warn", reset: null });
    expect(windows[1]).toMatchObject({ bar: 21, level: "normal" });
  });

  it("첫 조회 중·옛 값·값 없음의 문구", () => {
    expect(popupEntry("claude", undefined, PREFS, NOW)).toEqual({ windows: [], note: "사용량을 확인하고 있습니다", warn: false });
    expect(popupEntry("claude", { ...CLAUDE, error: "failed" }, PREFS, NOW)).toMatchObject({
      note: "10분 전 갱신 · 새로 읽지 못했습니다",
      warn: true,
    });
    const expired = row("claude", [five(95, at(-1))], "failed");
    expect(popupEntry("claude", expired, PREFS, NOW)).toEqual({ windows: [], note: "사용량을 읽지 못했습니다", warn: true });
  });

  it.each([
    ["codex", "denied", false, "Codex 로 시안을 한 번 만들면 다시 읽습니다"],
    ["codex", "denied", true, "Codex 로 시안을 한 번 만들면 다시 읽습니다"],
    ["openrouter", "denied", false, "사용량을 읽지 못했습니다"],
    ["claude", "limited", false, "사용량을 읽지 못했습니다"],
    ["claude", "limited", true, "새로 읽지 못했습니다"],
    ["agy", "outdated", false, "Antigravity 를 업데이트하면 사용량을 볼 수 있습니다"],
    ["openrouter", "keyLocked", false, "API 키 잠김"],
  ] as const)("실패 문구 %s %s 옛 값 %s", (provider, error, hasValue, text) => {
    expect(format(failureKey(provider, error, hasValue))).toBe(text);
  });
});
