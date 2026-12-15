// 화면 테스트 공용 AiOverview 고정값. 테스트만 import 한다(운영 코드에서 import 금지).
import type { AiOverview, ProviderRowDto, SubId } from "./settings";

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
