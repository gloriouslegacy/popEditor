import { call } from "./invoke";

export type Effort = "low" | "medium" | "high" | "xhigh" | "max";

/** 백엔드 `ChoiceDto`(모델·추론 강도 칸). model null = `CLI 기본값`(models 에는 없음, 화면이 맨 위에 붙임).
 * efforts 가 비면 그 제공자는 강도를 지원하지 않고 effort 는 null. */
export type ModelChoice = { model: string | null; effort: Effort | null; models: string[]; efforts: Effort[] };

/** 백엔드 `ProviderRowDto`(제공자 한 행). 키는 끝 4자리만 — 키 없음 null, 4자 이하 키는 빈 문자열.
 * keySupported false = 그 제공자는 키 등록을 지원하지 않음(키 환경변수 모름).
 * keyLocked = 저장한 키가 잠겨 읽을 수 없음(keyLast4 는 null).
 * unusableReason null = 사용 가능하거나 첫 확인 전. */
export type ProviderRowDto = {
  id: string;
  displayName: string;
  installed: boolean;
  login: "loggedIn" | "expired" | "loggedOut" | "checkFailed" | "checking";
  plan: "free" | "paid" | "unknown";
  imageInput: boolean;
  keySupported: boolean;
  keyLast4: string | null;
  keyLocked: boolean;
  unusableReason: "notInstalled" | "checkFailed" | "expired" | "loggedOut" | "freePlan" | null;
  dot: "green" | "red" | "gray";
  choice: ModelChoice;
};

/** 설정 창 전체(F2). badge `provider` 면 기본 제공자 id 는 `defaultProvider`. */
export type AiOverview = {
  rows: ProviderRowDto[];
  order: string[];
  badge: "checking" | "none" | "provider";
  defaultProvider: string | null;
};

/** 사용량을 조회할 수 있는 연결(F13). */
export type UsageProvider = "claude" | "codex" | "agy" | "openrouter";

/** 사용량 창 하나. usedPercent 는 0~100(반올림 전), resetsAt 은 RFC3339. */
export type UsageWindow = { usedPercent: number; resetsAt: string | null } & (
  | { kind: "fiveHour" | "weekly"; model: null; used: null; limit: null }
  | { kind: "modelWeekly"; model: string; used: null; limit: null }
  | { kind: "freeToday"; model: null; used: number; limit: number }
);

/** 연결 하나의 사용량. 쓸 수 있는 옛 값이 있으면 windows 와 error 가 함께 온다. */
export type UsageRow = {
  provider: UsageProvider;
  windows: UsageWindow[];
  plan: string | null;
  fetchedAt: string | null;
  error: "failed" | "denied" | "limited" | "outdated" | "keyLocked" | null;
};

export type UsagePrefs = {
  subUsage: boolean;
  usageDisplay: "used" | "remaining";
  usageFormat: "compact" | "verbose";
  usageHidden: UsageProvider[];
};

/** 첫 확인이 진행 중이면 끝날 때까지 기다린다. */
export const get = (): Promise<AiOverview> => call<AiOverview>("settings_get");

export const recheck = (): Promise<AiOverview> => call<AiOverview>("settings_recheck");

export const setOrder = (order: string[]): Promise<AiOverview> => call<AiOverview>("settings_set_order", { order });

/** 키 원문은 백엔드로만 보낸다. 실패 로그는 `call` 이 명령·코드만 남겨 키가 들어가지 않는다. */
export const saveKey = (id: string, key: string): Promise<AiOverview> => call<AiOverview>("settings_save_key", { id, key });

/** 목록 밖 모델·지원하지 않는 강도(강도를 지원하는 제공자의 null 포함)는 백엔드가 E_FORMAT 으로 거부, 저장 실패는 E_SAVE. */
export const setModel = (provider: string, model: string | null, effort: Effort | null): Promise<AiOverview> =>
  call<AiOverview>("settings_set_model", { provider, model, effort });

export const removeKey = (id: string): Promise<AiOverview> => call<AiOverview>("settings_delete_key", { id });

/** OS 잠금 해제 창을 띄운다(사용자가 `잠금 풀기` 를 누를 때만). */
export const unlockKeys = (): Promise<AiOverview> => call<AiOverview>("settings_unlock_keys");

/** force = 직접 새로고침(자동 조회를 쉬는 중에도 바로 조회). */
export const usage = (provider: UsageProvider, force: boolean): Promise<UsageRow> =>
  call<UsageRow>("settings_usage", { provider, force });

/** 저장된 값을 돌려준다. */
export const setUsage = (prefs: UsagePrefs): Promise<UsagePrefs> => call<UsagePrefs>("settings_set_usage", prefs);
