import { describe, expect, it } from "vitest";
import type { settings } from "../../../ipc";
import { makeOverview } from "../../../ipc/overview.testkit";
import { defaultPick, menuRows, requestChoice } from "./connChoice";

type Row = settings.ConnRow;

const conn = (id: settings.ConnId, group: Row["group"], over: Partial<Row> = {}): Row => ({
  id,
  group,
  transport: group === "sub" ? "cli" : "http",
  state: group === "sub" ? "connected" : null,
  lamp: group === "sub" ? "green" : null,
  direct: true,
  keyLast4: group === "key" ? "abcd" : null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, cliDefault: true, effort: null, models: [], efforts: [] },
  ...over,
});

const off = { direct: false };

// 표 순서와 다르게 섞어 둔다. 우선순위는 codex → claude → agy.
// 못 씀: agy 쓰지 않음, google 키 없음. 씀: claude·codex·anthropic·openai·openrouter.
const CONNS: Row[] = [
  conn("openrouter", "free", { keyLast4: null }),
  conn("google", "key", { ...off, keyLast4: null }),
  conn("claude", "sub", { choice: { model: "claude-opus-5-5", cliDefault: true, effort: "high", models: [], efforts: ["high"] } }),
  conn("anthropic", "key", { choice: { model: "claude-sonnet-5-5", cliDefault: true, effort: null, models: [], efforts: [] } }),
  conn("agy", "sub", { ...off, state: "disabled", lamp: "gray" }),
  conn("codex", "sub"),
  conn("openai", "key"),
];
const OV = makeOverview({ conns: CONNS, order: ["codex", "claude", "agy"], disabled: ["agy"] });

describe("menuRows 연결 메뉴 줄 (T21.9)", () => {
  it("7종 모두, 묶음 구독 → API 키 → 무료·묶음 안은 표 순서, 못 쓰면 상태 글자 키", () => {
    const lose: Partial<Record<settings.ConnId, Partial<Row>>> = {
      claude: { ...off, state: "loginNeeded" },
      openai: { ...off, keyLocked: true },
    };
    const ov = makeOverview({ conns: CONNS.map((c) => ({ ...c, ...lose[c.id] })) });
    expect(menuRows(ov)).toEqual([
      { id: "claude", group: "sub", usable: false, stateKey: "L_SUB_LOGIN_NEEDED" },
      { id: "agy", group: "sub", usable: false, stateKey: "L_SUB_DISABLED" },
      { id: "codex", group: "sub", usable: true, stateKey: null },
      { id: "google", group: "key", usable: false, stateKey: "L_AI_STATUS_KEY_MISSING" },
      { id: "anthropic", group: "key", usable: true, stateKey: null },
      { id: "openai", group: "key", usable: false, stateKey: "L_AI_STATUS_KEY_LOCKED" },
      { id: "openrouter", group: "free", usable: true, stateKey: null },
    ]);
  });

  it("확인 중 구독은 못 씀·`확인 중` 글자, 연결 행이 없으면 빈 목록", () => {
    const ov = makeOverview({ conns: [conn("codex", "sub", { ...off, state: "checking" })] });
    expect(menuRows(ov)).toEqual([{ id: "codex", group: "sub", usable: false, stateKey: "L_SUB_CHECKING" }]);
    expect(menuRows(makeOverview())).toEqual([]);
  });
});

describe("defaultPick 칩 처음 값 (T22.1)", () => {
  const withDefault = (d: settings.ConnId | null) => ({ ...OV, default: d });
  const cases: [string, settings.ConnId | null, "generate" | "editor", settings.ConnId | null, string][] = [
    ["생성: 기본 AI 있음 — 마지막 연결은 보지 않음", "codex", "generate", "anthropic", "codex"],
    ["생성: 기본 AI 없음", null, "generate", "anthropic", "NO_DEFAULT"],
    ["편집기: 마지막 연결 direct", "codex", "editor", "anthropic", "anthropic"],
    ["편집기: 마지막 연결 못 씀 → 기본 AI", "codex", "editor", "agy", "codex"],
    ["편집기: 마지막 연결 없음 → 기본 AI", "codex", "editor", null, "codex"],
    ["편집기: 둘 다 없음", null, "editor", null, "NO_DEFAULT"],
    ["편집기: 마지막 못 쓰고 기본 AI 없음", null, "editor", "google", "NO_DEFAULT"],
    ["생성: 못 쓰는 기본 AI 도 그대로(F22 바꾸지 않음)", "google", "generate", null, "google"],
    ["편집기: 마지막 못 쓰면 못 쓰는 기본 AI 그대로", "agy", "editor", "google", "agy"],
  ];
  it.each(cases)("%s", (_name, def, place, last, want) => {
    expect(defaultPick(withDefault(def), place, last)).toBe(want);
  });
});

describe("requestChoice", () => {
  it("고른 연결의 모델·강도 설정값", () => {
    expect(requestChoice(OV, "claude")).toEqual({ provider: "claude", model: "claude-opus-5-5", effort: "high" });
    expect(requestChoice(OV, "anthropic")).toEqual({ provider: "anthropic", model: "claude-sonnet-5-5", effort: null });
  });
});
