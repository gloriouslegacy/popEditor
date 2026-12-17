import { describe, expect, it } from "vitest";
import type { settings } from "../../ipc";
import { subConn } from "../../ipc/overview.testkit";
import { connName, effortKey, fullName, modelLabel, modelShort, shortName, statusKey, subStateKey } from "./connText";

const key = (over: Partial<settings.ConnRow> = {}): settings.ConnRow =>
  subConn("claude", { id: "openai", group: "key", transport: "http", state: null, lamp: null, ...over });
const choice = (model: string | null, models: string[]) => ({ model, cliDefault: true, effort: null, models, efforts: [] });

describe("connText", () => {
  it("연결 이름·칩 이름: 키 연결만 짧은 이름표", () => {
    expect(connName("claude")).toBe("Claude");
    expect(shortName(subConn("claude"))).toBe("Claude");
    expect(shortName(key())).toBe("OpenAI 키");
  });

  it("메뉴 긴 이름: 구독·API 키·무료", () => {
    expect([fullName("claude"), fullName("openai"), fullName("openrouter")]).toEqual(["Claude 구독", "OpenAI API 키", "OpenRouter 무료"]);
  });

  it("구독 상태는 camelCase → L_SUB_ 키, 키 연결은 쓸 수 있음·잠김·없음", () => {
    expect(subStateKey("notSubscription")).toBe("L_SUB_NOT_SUBSCRIPTION");
    expect(statusKey(subConn("codex", { state: "loginNeeded" }))).toBe("L_SUB_LOGIN_NEEDED");
    expect(statusKey(key({ direct: true }))).toBe("L_AI_STATUS_USABLE");
    expect(statusKey(key({ direct: false, keyLocked: true }))).toBe("L_AI_STATUS_KEY_LOCKED");
    expect(statusKey(key({ direct: false }))).toBe("L_AI_STATUS_KEY_MISSING");
  });

  it("강도 키", () => {
    expect(effortKey("xhigh")).toBe("L_AI_EFFORT_XHIGH");
  });

  it("설정값 모델: 고른 모델, 없으면 CLI 는 `CLI 기본값`·HTTP 는 첫 모델", () => {
    expect(modelLabel(subConn("claude", { choice: choice("m-2", ["m-1", "m-2"]) }))).toBe("m-2");
    expect(modelLabel(subConn("claude", { choice: choice(null, ["m-1"]) }))).toBe("CLI 기본값");
    expect(modelLabel(key({ choice: choice(null, ["m-1"]) }))).toBe("m-1");
    expect(modelLabel(key({ choice: choice(null, []) }))).toBe("");
  });

  it("모델 짧은 이름: 이름표에 있으면 짧은 이름, 없으면 ID, id 없으면 설정값 모델", () => {
    const c = key({ choice: { ...choice(null, ["m-1", "m-2"]), shorts: { "m-1": "One" } } });
    expect(modelShort(c, "m-1")).toBe("One");
    expect(modelShort(c, "m-2")).toBe("m-2");
    expect(modelShort(c)).toBe("One");
    expect(modelShort(subConn("claude", { choice: choice(null, ["m-1"]) }))).toBe("CLI 기본값");
  });
});
