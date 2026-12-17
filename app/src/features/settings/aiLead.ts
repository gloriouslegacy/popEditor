import type { settings } from "../../ipc";

export type AiLead = "checking" | "default" | "noDefault" | "noAi";

/** 기본 AI 안내 상태(F22·F26) — 상태줄 배지와 홈 띠(`noDefault`)의 단일 원천.
 * 기본 AI 는 연결 행에 있을 때만 있음으로 본다(못 쓰는 상태여도 있음). */
export function aiLead(ov: settings.AiOverview | null): AiLead {
  if (!ov || ov.connBadge.state === "checking") return "checking";
  if (ov.conns.some((c) => c.id === ov.default)) return "default";
  return ov.connBadge.state === "conn" ? "noDefault" : "noAi";
}
