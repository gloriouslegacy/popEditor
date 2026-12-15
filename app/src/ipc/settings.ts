import { Channel } from "@tauri-apps/api/core";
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

/** 구독 연결(기본 우선순위 순). */
export type SubId = "claude" | "codex" | "agy";

/** 사용량을 조회할 수 있는 연결(F13). */
export type UsageProvider = SubId | "openrouter";

/** API 키 연결. */
export type KeyConnId = "anthropic" | "openai" | "google";

export type ConnId = UsageProvider | KeyConnId;

/** 백엔드 `ConnRowDto`(연결 한 행). state·lamp 는 구독만 있고 키·무료 연결은 null.
 * keyLast4 는 API 키 연결만(4자 이하 키는 빈 문자열). direct = 생성·편집기에서 직접 고를 수 있음(키·무료 연결은 읽을 수 있는 키가 있음). */
export type ConnRow = {
  id: ConnId;
  group: "sub" | "key" | "free";
  transport: "cli" | "http";
  state:
    | "checking"
    | "notInstalled"
    | "loginNeeded"
    | "loggingIn"
    | "connected"
    | "notSubscription"
    | "checkFailed"
    | "freeBlocked"
    | "disabled"
    | null;
  lamp: "gray" | "blue" | "green" | "yellow" | "red" | null;
  auto: boolean;
  direct: boolean;
  keyLast4: string | null;
  keyLocked: boolean;
  imageInput: boolean;
  choice: ModelChoice;
};

export type UsagePrefs = {
  subUsage: boolean;
  usageDisplay: "used" | "remaining";
  usageFormat: "compact" | "verbose";
  usageHidden: UsageProvider[];
};

/** 백엔드 `General`(일반 항목, F12). */
export type General = {
  theme: "system" | "dark" | "light";
  chatFont: "small" | "medium" | "large";
  spellcheck: boolean;
  autoUpdate: boolean;
};

/** 설정 창 전체(F2). badge `provider` 면 기본 제공자 id 는 `defaultProvider`. conns 는 연결 7종(표 순서).
 * modelsFailed = 모델 목록 조회가 실패한 연결 id(연결 표 순서). disabled = '이 앱에서 쓰지 않음' 구독.
 * auto = 우선순위상 첫 `connected` 구독(앞 순위가 확인 중이거나 없으면 null). keyLocked = 키링 잠김.
 * connBadge(F10 배지): state `conn` 이면 자동 대상은 `auto`, dots 는 구독 점(우선순위 순). */
export type AiOverview = {
  rows: ProviderRowDto[];
  order: string[];
  usage: UsagePrefs;
  general: General;
  badge: "checking" | "none" | "provider";
  defaultProvider: string | null;
  modelsFailed: ConnId[];
  conns: ConnRow[];
  disabled: SubId[];
  auto: SubId | null;
  connBadge: { state: "checking" | "conn" | "none"; dots: { id: SubId; lamp: NonNullable<ConnRow["lamp"]> }[] };
  keyLocked: boolean;
};

/** 사용량 창 하나. usedPercent 는 0~100(반올림 전), resetsAt 은 RFC3339. */
export type UsageWindow = { usedPercent: number; resetsAt: string | null } & (
  | { kind: "fiveHour" | "weekly"; model: null; used: null; limit: null }
  | { kind: "modelWeekly"; model: string; used: null; limit: null }
  | { kind: "freeToday"; model: null; used: number; limit: number }
);

/** 연결 하나의 사용량. 쓸 수 있는 옛 값이 있으면 windows 와 error 가 함께 온다.
 * deferred = 생성·로그인이 도는 동안이라 조회하지 않고 보관 값만 줌(끝난 뒤 다시 물어야 한다).
 * hidden = 보일 사용량이 없는 로그인(API 키로 로그인한 Codex) — 화면이 그 연결을 뺀다. */
export type UsageRow = {
  provider: UsageProvider;
  windows: UsageWindow[];
  plan: string | null;
  fetchedAt: string | null;
  error: "failed" | "denied" | "limited" | "outdated" | "keyLocked" | null;
  deferred: boolean;
  hidden: boolean;
};

/** 첫 확인이 진행 중이면 끝날 때까지 기다린다. */
export const get = (): Promise<AiOverview> => call<AiOverview>("settings_get");

export const recheck = (): Promise<AiOverview> => call<AiOverview>("settings_recheck");

export const setOrder = (order: string[]): Promise<AiOverview> => call<AiOverview>("settings_set_order", { order });

/** enabled false = '이 앱에서 쓰지 않음'. */
export const setEnabled = (provider: SubId, enabled: boolean): Promise<AiOverview> =>
  call<AiOverview>("settings_set_enabled", { provider, enabled });

/** 키 원문은 백엔드로만 보낸다. 실패 로그는 `call` 이 명령·코드만 남겨 키가 들어가지 않는다. */
export const saveKey = (id: string, key: string): Promise<AiOverview> => call<AiOverview>("settings_save_key", { id, key });

/** 목록 밖 모델·지원하지 않는 강도(강도를 지원하는 제공자의 null 포함)는 백엔드가 E_FORMAT 으로 거부, 저장 실패는 E_SAVE. */
export const setModel = (provider: string, model: string | null, effort: Effort | null): Promise<AiOverview> =>
  call<AiOverview>("settings_set_model", { provider, model, effort });

export const refreshModels = (provider: string): Promise<AiOverview> => call<AiOverview>("settings_refresh_models", { provider });

export const removeKey =(id: string): Promise<AiOverview> => call<AiOverview>("settings_delete_key", { id });

/** 목록 밖 값은 E_FORMAT, 쓰기 실패 E_SAVE. 저장된 값을 돌려주고 메인 창 테마는 백엔드가 맞춘다. */
export const setGeneral = (general: General): Promise<General> => call<General>("settings_set_general", general);

/** 로그인할 수 있는 연결. 코드 붙여넣기는 CLI 연결(claude·codex)만. */
export type LoginConn = "claude" | "codex" | "openrouter";

/** 로그인 진행(백엔드 `LoginEvent`): started → [url] → finished | failed | cancelled | timedOut, 끝 이벤트는 한 번.
 * url 은 CLI 가 출력한 인가 주소(허용 호스트만). failed 는 AppError 모양이 펼쳐 실린다. */
export type LoginEvent =
  | { type: "started" }
  | { type: "url"; url: string }
  | { type: "finished"; overview: AiOverview }
  | { type: "failed"; code: string; message: string; params: Record<string, string> }
  | { type: "cancelled" }
  | { type: "timedOut" };

/** 로그인 시작(F12). 핸들러를 보내기 전에 단다. 돌려준 함수는 구독만 끊는다(멈춤은 `loginCancel`). */
export const login = async (provider: LoginConn, switchAccount: boolean, onEvent: (event: LoginEvent) => void): Promise<() => void> => {
  const channel = new Channel<LoginEvent>(onEvent);
  await call<void>("settings_login", { provider, switchAccount, onEvent: channel });
  return () => {
    channel.onmessage = () => {};
  };
};

export const loginCancel = (provider: LoginConn): Promise<void> => call<void>("settings_login_cancel", { provider });

/** 브라우저에서 받은 코드(1~2048자·공백 없음, 밖이면 E_FORMAT). */
export const loginCode = (provider: "claude" | "codex", code: string): Promise<void> => call<void>("settings_login_code", { provider, code });

/** CLI 연결은 CLI 로그아웃, openrouter 는 연결 해제(키링 삭제). */
export const logout = (provider: LoginConn): Promise<AiOverview> => call<AiOverview>("settings_logout", { provider });

/** OS 잠금 해제 창을 띄운다(사용자가 `잠금 풀기` 를 누를 때만). */
export const unlockKeys = (): Promise<AiOverview> => call<AiOverview>("settings_unlock_keys");

/** force = 직접 새로고침(자동 조회를 쉬는 중에도 바로 조회). */
export const usage = (provider: UsageProvider, force: boolean): Promise<UsageRow> =>
  call<UsageRow>("settings_usage", { provider, force });

/** 저장된 값을 돌려준다. */
export const setUsage = (prefs: UsagePrefs): Promise<UsagePrefs> => call<UsagePrefs>("settings_set_usage", prefs);

/** 기본 브라우저로 열 대상의 이름. 주소는 백엔드만 안다(모르는 대상 E_FORMAT). */
export type LinkTarget = `usage:${KeyConnId}` | "source" | `install:${ConnId}` | `login:${ConnId}`;

export const openLink = (target: LinkTarget): Promise<void> => call<void>("settings_open_link", { target });
