// 화면 테스트 공용 AiOverview 고정값. 테스트만 import 한다(운영 코드에서 import 금지).
import type { AiOverview, ConnRow, SubId } from "./settings";

const SUBS: SubId[] = ["claude", "codex", "agy"];

const EFFORTS: ConnRow["choice"]["efforts"] = ["low", "medium", "high", "xhigh", "max"];
const CLAUDE_SHORTS = { "claude-opus-5-5": "Opus", "claude-sonnet-5-5": "Sonnet", "claude-haiku-5-5": "Haiku", "claude-fable-5-2": "Fable" };
const CLAUDE_MODELS = Object.keys(CLAUDE_SHORTS);
/** 백엔드 claude 행 기본값(F18): CLI 기본값 없음·Sonnet·높음. */
export const CLAUDE_CHOICE: ConnRow["choice"] = {
  model: "claude-sonnet-5-5",
  cliDefault: false,
  effort: "high",
  models: CLAUDE_MODELS,
  efforts: EFFORTS,
  shorts: CLAUDE_SHORTS,
  effortsByModel: Object.fromEntries(CLAUDE_MODELS.map((m) => [m, EFFORTS])),
};

/** 필수 칸을 기본값(기본 AI 없음, 구독 순서 claude→codex→agy, 연결 행 없음, 일반 항목은 백엔드 기본값)으로 채우고 `over` 로 덮어쓴다. */
export const makeOverview = (over: Partial<AiOverview> = {}): AiOverview => ({
  default: null,
  order: [...SUBS],
  usage: { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] },
  general: { theme: "system", chatFont: "medium", spellcheck: true, autoUpdate: true, language: "system" },
  modelsFailed: [],
  conns: [],
  disabled: [],
  connBadge: { state: "conn", dots: SUBS.map((id) => ({ id, lamp: "green" })) },
  keyLocked: false,
  ...over,
});

/** 구독 연결 행. 기본은 연결됨·초록. `state` 를 connected 밖으로 덮으면 회색·직접 고를 수 없음. */
export function subConn(id: SubId, over: Partial<ConnRow> = {}): ConnRow {
  const on = (over.state ?? "connected") === "connected";
  return {
    id,
    group: "sub",
    transport: "cli",
    state: "connected",
    lamp: on ? "green" : "gray",
    direct: on,
    keyLast4: null,
    keyLocked: false,
    imageInput: true,
    choice: { model: null, cliDefault: true, effort: null, models: [], efforts: [], shorts: {}, effortsByModel: {} },
    ...over,
  };
}

/** `makeOverview` 에 펼쳐 넣는 새 칸: conns 그대로, connBadge = 직접 쓸 수 있는 행이 있으면 conn(없으면 none)·점은 행 lamp. */
export function subConns(...conns: ConnRow[]): Pick<AiOverview, "conns" | "connBadge"> {
  const dots = conns.map((c) => ({ id: c.id as SubId, lamp: c.lamp ?? "gray" }));
  return { conns, connBadge: { state: conns.some((c) => c.direct) ? "conn" : "none", dots } };
}
