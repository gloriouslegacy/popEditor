import { describe, expect, it } from "vitest";
import type { AiOverview, settings } from "../../../ipc";
import { makeOverview } from "../../../ipc/overview.testkit";
import { providerError } from "./providerError";

const conn = (id: settings.ConnId, over: Partial<settings.ConnRow> = {}): settings.ConnRow => ({
  id,
  group: "sub",
  transport: "cli",
  state: "connected",
  lamp: "green",
  direct: true,
  keyLast4: null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, cliDefault: true, effort: null, models: [], efforts: [] },
  ...over,
});
const key = (id: settings.KeyConnId, over: Partial<settings.ConnRow>) =>
  conn(id, { group: "key", transport: "http", state: null, lamp: null, ...over });

// Claude 연결됨, Codex 로그인 필요, Agy 구독이 아닌 방식(직접만), Anthropic 키 있음·OpenAI 키 없음·Google 키 잠김.
const OV = makeOverview({
  order: ["claude", "codex", "agy"],
  conns: [
    conn("claude"),
    conn("codex", { state: "loginNeeded", lamp: "gray", direct: false }),
    conn("agy", { state: "notSubscription", lamp: "yellow" }),
    key("anthropic", { keyLast4: "abcd" }),
    key("openai", { direct: false }),
    key("google", { direct: false, keyLocked: true }),
  ],
});
const NONE: AiOverview = {
  ...OV,
  conns: OV.conns.map((c) => (c.group === "sub" ? { ...c, state: "notInstalled", lamp: "gray", direct: false } : c)),
  connBadge: { state: "none", dots: OV.connBadge.dots.map((d) => ({ ...d, lamp: "gray" })) },
};
const checking = (ov: AiOverview): AiOverview => ({ ...ov, connBadge: { ...ov.connBadge, state: "checking" } });

const NO_PROVIDER = "E_NO_PROVIDER: 사용할 수 있는 AI 제공자가 없습니다";
const CODEX_UNUSABLE = "E_PROVIDER_UNUSABLE: Codex를 사용할 수 없습니다: 로그인 필요";

describe("providerError", () => {
  it("첫 상태 확인 전에는 막지 않는다", () => {
    expect(providerError(null, null)).toBeNull();
    expect(providerError(checking(NONE), null)).toBeNull();
    expect(providerError(checking(OV), "codex")).toBeNull();
  });

  it("null(고른 연결 없음)은 늘 E_NO_PROVIDER", () => {
    expect(providerError(OV, null)).toBe(NO_PROVIDER);
    expect(providerError(NONE, null)).toBe(NO_PROVIDER);
  });

  it("고른 연결은 direct 일 때만 통과, 아니면 짧은 이름·카드 상태 글자를 담은 E_PROVIDER_UNUSABLE", () => {
    expect(providerError(OV, "claude")).toBeNull();
    expect(providerError(OV, "codex")).toBe(CODEX_UNUSABLE);
  });

  it("구독이 아닌 방식·키 있는 연결은 직접 고르면 통과, 키 없음·잠김은 거부, 연결 표에 없는 id 는 E_NO_PROVIDER (백엔드 select 와 같음)", () => {
    expect(providerError(OV, "agy")).toBeNull();
    expect(providerError(NONE, "anthropic")).toBeNull();
    expect(providerError(OV, "openai")).toBe("E_PROVIDER_UNUSABLE: OpenAI를 사용할 수 없습니다: API 키 없음");
    expect(providerError(OV, "google")).toBe("E_PROVIDER_UNUSABLE: Google를 사용할 수 없습니다: API 키 잠김");
    expect(providerError(OV, "gemini")).toBe(NO_PROVIDER);
  });
});
