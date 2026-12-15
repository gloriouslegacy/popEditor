import { describe, expect, it } from "vitest";
import type { AiOverview, ProviderRowDto } from "../../ipc";
import { providerError } from "./providerError";

const row = (id: string, displayName: string, over: Partial<ProviderRowDto> = {}): ProviderRowDto => ({
  id,
  displayName,
  installed: true,
  login: "loggedIn",
  plan: "paid",
  imageInput: true,
  keySupported: true,
  keyLast4: null,
  keyLocked: false,
  unusableReason: null,
  dot: "green",
  choice: { model: null, effort: null, models: [], efforts: [] },
  ...over,
});

// Claude 사용 가능, Codex 로그인 만료. 기본 = Claude.
const OV: AiOverview = {
  rows: [row("claude", "Claude"), row("codex", "ChatGPT/Codex", { login: "expired", unusableReason: "expired", dot: "red" })],
  order: ["claude", "codex"],
  usage: { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] },
  badge: "provider",
  defaultProvider: "claude",
  conns: [],
  modelsFailed: [],
};
const NONE: AiOverview = { ...OV, rows: OV.rows.map((r) => ({ ...r, unusableReason: "notInstalled" })), badge: "none", defaultProvider: null };

const NO_PROVIDER = "E_NO_PROVIDER: 사용할 수 있는 AI 제공자가 없습니다";
const CODEX_UNUSABLE = "E_PROVIDER_UNUSABLE: ChatGPT/Codex를 사용할 수 없습니다: 로그인 만료";

describe("providerError", () => {
  it("첫 상태 확인 전에는 auto 와 상관없이 막지 않는다", () => {
    for (const auto of [true, false]) {
      expect(providerError(null, null, auto)).toBeNull();
      expect(providerError({ ...NONE, badge: "checking" }, null, auto)).toBeNull();
      expect(providerError({ ...OV, badge: "checking" }, "codex", auto)).toBeNull();
    }
  });

  it("null 은 auto 면 기본 제공자가 있을 때 통과, auto 아니면 늘 E_NO_PROVIDER", () => {
    expect(providerError(OV, null, true)).toBeNull();
    expect(providerError(NONE, null, true)).toBe(NO_PROVIDER);
    expect(providerError(OV, null, false)).toBe(NO_PROVIDER);
    expect(providerError(NONE, null, false)).toBe(NO_PROVIDER);
  });

  it("고른 제공자는 사용 가능일 때만 통과, 아니면 이름·상태를 담은 E_PROVIDER_UNUSABLE", () => {
    for (const auto of [true, false]) {
      expect(providerError(OV, "claude", auto)).toBeNull();
      expect(providerError(OV, "codex", auto)).toBe(CODEX_UNUSABLE);
    }
  });
});
