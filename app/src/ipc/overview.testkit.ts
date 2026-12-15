// 화면 테스트 공용 AiOverview 고정값. 테스트만 import 한다(운영 코드에서 import 금지).
import type { AiOverview, ConnRow, ProviderRowDto, SubId } from "./settings";

const SUBS: SubId[] = ["claude", "codex", "agy"];

const subRow = (id: SubId): ProviderRowDto => ({
  id,
  displayName: id,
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
});

/** 필수 칸을 기본값(구독 claude→codex→agy 모두 사용 가능, 기본·자동 claude, 연결 행 없음, 일반 항목은 백엔드 기본값)으로 채우고 `over` 로 덮어쓴다. */
export const makeOverview = (over: Partial<AiOverview> = {}): AiOverview => ({
  rows: SUBS.map(subRow),
  order: [...SUBS],
  usage: { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] },
  general: { theme: "system", chatFont: "medium", spellcheck: true, autoUpdate: true },
  badge: "provider",
  defaultProvider: "claude",
  modelsFailed: [],
  conns: [],
  disabled: [],
  auto: "claude",
  connBadge: { state: "conn", dots: SUBS.map((id) => ({ id, lamp: "green" })) },
  keyLocked: false,
  ...over,
});

/** 구독 연결 행. 기본은 연결됨·초록. `state` 를 connected 밖으로 덮으면 회색·자동 아님·직접 고를 수 없음. */
export function subConn(id: SubId, over: Partial<ConnRow> = {}): ConnRow {
  const on = (over.state ?? "connected") === "connected";
  return {
    id,
    group: "sub",
    transport: "cli",
    state: "connected",
    lamp: on ? "green" : "gray",
    auto: on,
    direct: on,
    keyLast4: null,
    keyLocked: false,
    imageInput: true,
    choice: { model: null, effort: null, models: [], efforts: [] },
    ...over,
  };
}

/** `makeOverview` 에 펼쳐 넣는 새 칸: conns 그대로, auto = 첫 자동 행, connBadge = 자동 행이 있으면 conn(없으면 none)·점은 행 lamp. */
export function subConns(...conns: ConnRow[]): Pick<AiOverview, "conns" | "auto" | "connBadge"> {
  const auto = (conns.find((c) => c.auto)?.id ?? null) as SubId | null;
  const dots = conns.map((c) => ({ id: c.id as SubId, lamp: c.lamp ?? "gray" }));
  return { conns, auto, connBadge: { state: auto ? "conn" : "none", dots } };
}

const SUB_OF: Record<NonNullable<ProviderRowDto["unusableReason"]>, [ConnRow["state"], NonNullable<ConnRow["lamp"]>]> = {
  notInstalled: ["notInstalled", "gray"],
  expired: ["loginNeeded", "gray"],
  loggedOut: ["loginNeeded", "gray"],
  checkFailed: ["checkFailed", "red"],
  freePlan: ["freeBlocked", "red"],
};

/** 옛 rows·badge·defaultProvider 꼴 고정값에 같은 뜻의 새 칸(구독 conns·auto·connBadge)을 채운다.
 * 옛 칸으로 그리는 생성·편집기 화면 테스트용 — 판정(providerError)은 새 칸을 본다. */
export function withConns(ov: AiOverview): AiOverview {
  const conns = ov.rows.map((r): ConnRow => {
    const [state, lamp] = r.unusableReason ? SUB_OF[r.unusableReason] : (["connected", "green"] as const);
    const direct = state === "connected";
    const id = r.id as SubId;
    return { id, group: "sub", transport: "cli", state, lamp, auto: direct, direct, keyLast4: null, keyLocked: false, imageInput: r.imageInput, choice: r.choice };
  });
  const state = ov.badge === "provider" ? "conn" : ov.badge;
  const dots = conns.map((c) => ({ id: c.id as SubId, lamp: c.lamp ?? "gray" }));
  return { ...ov, conns, auto: ov.defaultProvider as SubId | null, connBadge: { state, dots } };
}
