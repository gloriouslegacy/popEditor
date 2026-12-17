import { describe, expect, it } from "vitest";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { aiLead } from "./aiLead";

describe("aiLead (T26.1)", () => {
  it("확인 전·첫 확인 중이면 checking", () => {
    expect(aiLead(null)).toBe("checking");
    expect(aiLead(makeOverview({ connBadge: { state: "checking", dots: [] } }))).toBe("checking");
  });

  it("기본 AI 가 연결 행에 있으면 못 쓰는 상태여도 default", () => {
    expect(aiLead(makeOverview({ default: "claude", ...subConns(subConn("claude")) }))).toBe("default");
    expect(aiLead(makeOverview({ default: "codex", ...subConns(subConn("codex", { state: "loginNeeded" })) }))).toBe("default");
  });

  it("쓸 수 있는 연결이 있고 기본 AI 가 없으면 noDefault(홈 띠 보임)", () => {
    expect(aiLead(makeOverview({ ...subConns(subConn("claude")) }))).toBe("noDefault");
  });

  it("쓸 수 있는 연결이 없으면 noAi(홈 띠 없음)", () => {
    expect(aiLead(makeOverview({ ...subConns(subConn("claude", { state: "loginNeeded" })) }))).toBe("noAi");
    expect(aiLead(makeOverview({ ...subConns() }))).toBe("noAi");
  });
});
