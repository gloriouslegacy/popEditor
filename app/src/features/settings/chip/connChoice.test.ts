import { describe, expect, it } from "vitest";
import type { settings } from "../../../ipc";
import { makeOverview } from "../../../ipc/overview.testkit";
import { autoTarget, defaultPick, requestChoice, usableGroups } from "./connChoice";

type Row = settings.ConnRow;

const conn = (id: settings.ConnId, group: Row["group"], over: Partial<Row> = {}): Row => ({
  id,
  group,
  transport: group === "sub" ? "cli" : "http",
  state: group === "sub" ? "connected" : null,
  lamp: group === "sub" ? "green" : null,
  auto: group === "sub",
  direct: true,
  keyLast4: group === "key" ? "abcd" : null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, cliDefault: true, effort: null, models: [], efforts: [] },
  ...over,
});

const off = { auto: false, direct: false };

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
const OV = makeOverview({ conns: CONNS, order: ["codex", "claude", "agy"], disabled: ["agy"], auto: "codex" });

const ids = (ov: settings.AiOverview) => usableGroups(ov).map((g) => [g.group, g.conns.map((c) => c.id)]);

describe("usableGroups (T12.12)", () => {
  it("묶음은 구독 → API 키 → 무료, 구독은 우선순위 순, 키·무료는 표 순서", () => {
    expect(ids(OV)).toEqual([
      ["sub", ["codex", "claude"]],
      ["key", ["anthropic", "openai"]],
      ["free", ["openrouter"]],
    ]);
  });

  it("로그인 안 됨·키 없음·잠김·쓰지 않음 연결은 빠지고 빈 묶음은 없다", () => {
    const ov = makeOverview({
      order: ["claude", "codex", "agy"],
      keyLocked: true,
      conns: [
        conn("claude", "sub", { ...off, state: "loginNeeded", lamp: "gray" }),
        conn("codex", "sub", { ...off, state: "disabled", lamp: "gray" }),
        conn("agy", "sub", { auto: false, state: "notSubscription", lamp: "yellow" }),
        conn("anthropic", "key", { ...off, keyLast4: null }),
        conn("openai", "key", { ...off, keyLast4: null, keyLocked: true }),
        conn("openrouter", "free", { ...off, keyLast4: null, keyLocked: true }),
      ],
      auto: null,
    });
    expect(ids(ov)).toEqual([["sub", ["agy"]]]);
  });

  it("우선순위에 없는 구독은 넣지 않는다(백엔드 판정과 같음)", () => {
    expect(ids({ ...OV, order: ["claude"] })[0]).toEqual(["sub", ["claude"]]);
  });
});

describe("autoTarget", () => {
  it("자동 대상 연결 행, 없으면 null", () => {
    expect(autoTarget(OV)?.id).toBe("codex");
    expect(autoTarget({ ...OV, auto: null })).toBeNull();
  });
});

describe("defaultPick (T7.9 화면 몫)", () => {
  it("마지막 사용 연결이 쓸 수 있으면 그것(API 키·무료 포함)", () => {
    expect(defaultPick(OV, "claude")).toBe("claude");
    expect(defaultPick(OV, "anthropic")).toBe("anthropic");
    expect(defaultPick(OV, "openrouter")).toBe("openrouter");
  });

  it("마지막 사용 연결이 못 쓰거나 사라졌거나 없으면 자동", () => {
    for (const last of ["agy", "google", "chatgpt", null]) expect(defaultPick(OV, last)).toBe("auto");
  });

  it("자동 대상도 없으면 E_NO_PROVIDER, 마지막 연결을 쓸 수 있으면 그대로", () => {
    const noAuto = { ...OV, auto: null };
    expect(defaultPick(noAuto, "google")).toBe("E_NO_PROVIDER");
    expect(defaultPick(noAuto, null)).toBe("E_NO_PROVIDER");
    expect(defaultPick(noAuto, "openai")).toBe("openai");
  });
});

describe("requestChoice", () => {
  it("자동이면 null", () => {
    expect(requestChoice(OV, "auto")).toBeNull();
  });

  it("고른 연결의 모델·강도 설정값", () => {
    expect(requestChoice(OV, "claude")).toEqual({ provider: "claude", model: "claude-opus-5-5", effort: "high" });
    expect(requestChoice(OV, "anthropic")).toEqual({ provider: "anthropic", model: "claude-sonnet-5-5", effort: null });
  });
});
