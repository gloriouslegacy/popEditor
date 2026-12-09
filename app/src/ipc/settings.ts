import { call } from "./invoke";

export type AuthMode = "account" | "apiKey";

export type Effort = "low" | "medium" | "high" | "xhigh" | "max";

/** 백엔드 `ChoiceDto`(모델·추론 강도 칸). model null = `CLI 기본값`(models 에는 없음, 화면이 맨 위에 붙임).
 * efforts 가 비면 그 제공자는 강도를 지원하지 않고 effort 는 null. */
export type ModelChoice = { model: string | null; effort: Effort | null; models: string[]; efforts: Effort[] };

/** 백엔드 `ProviderRowDto`(제공자 한 행). 키는 끝 4자리만 — 키 없음 null, 4자 이하 키는 빈 문자열.
 * keySupported false = 그 제공자는 API 키 방식을 고를 수 없음(키 환경변수 모름).
 * keyLocked = 저장한 키가 잠겨 읽을 수 없음(인증 방식과 무관, keyLast4 는 null).
 * unusableReason null = 사용 가능하거나 첫 확인 전. */
export type ProviderRowDto = {
  id: string;
  displayName: string;
  installed: boolean;
  login: "loggedIn" | "expired" | "loggedOut" | "checkFailed" | "checking";
  plan: "free" | "paid" | "unknown";
  imageInput: boolean;
  auth: AuthMode;
  keySupported: boolean;
  keyLast4: string | null;
  keyLocked: boolean;
  unusableReason: "notInstalled" | "keyMissing" | "keyLocked" | "checkFailed" | "expired" | "loggedOut" | "freePlan" | null;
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

/** 첫 확인이 진행 중이면 끝날 때까지 기다린다. */
export const get = (): Promise<AiOverview> => call<AiOverview>("settings_get");

export const recheck = (): Promise<AiOverview> => call<AiOverview>("settings_recheck");

export const setOrder = (order: string[]): Promise<AiOverview> => call<AiOverview>("settings_set_order", { order });

/** 키가 없으면 apiKey 는 백엔드가 E_FORMAT 으로 거부. */
export const setAuth = (id: string, mode: AuthMode): Promise<AiOverview> => call<AiOverview>("settings_set_auth", { id, mode });

/** 키 원문은 백엔드로만 보낸다. 실패 로그는 `call` 이 명령·코드만 남겨 키가 들어가지 않는다. */
export const saveKey = (id: string, key: string): Promise<AiOverview> => call<AiOverview>("settings_save_key", { id, key });

/** 목록 밖 모델·지원하지 않는 강도(강도를 지원하는 제공자의 null 포함)는 백엔드가 E_FORMAT 으로 거부, 저장 실패는 E_SAVE. */
export const setModel = (provider: string, model: string | null, effort: Effort | null): Promise<AiOverview> =>
  call<AiOverview>("settings_set_model", { provider, model, effort });

export const removeKey = (id: string): Promise<AiOverview> => call<AiOverview>("settings_delete_key", { id });

/** OS 잠금 해제 창을 띄운다(사용자가 `잠금 풀기` 를 누를 때만). */
export const unlockKeys = (): Promise<AiOverview> => call<AiOverview>("settings_unlock_keys");
