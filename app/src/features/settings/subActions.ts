import type { settings } from "../../ipc";

type State = NonNullable<settings.ConnRow["state"]>;

/** 구독 카드 동작. checking = 꺼진 `확인 중…` 주 버튼(누를 것 없음). */
export type SubAct = "install" | "login" | "retry" | "cancel" | "logout" | "switch" | "recheck" | "disable" | "enable" | "checking";
export type SubBtn = { act: SubAct; key: string; off: boolean };
export type SubActions = { main: SubBtn | null; menu: SubBtn[] };

/** login: 앱 전체 로그인 하나가 이 카드(this)·다른 카드(other)에서 도는지. failed = 이 카드의 마지막 로그인이 실패. */
export type SubInput = {
  id: settings.SubId;
  state: State;
  login: "none" | "this" | "other";
  failed: boolean;
  starting: boolean;
  busy: boolean;
};

const KEY: Record<SubAct, string> = {
  install: "L_SUB_INSTALL_GUIDE",
  login: "L_SUB_LOGIN",
  retry: "L_SUB_RETRY",
  cancel: "L_SUB_LOGIN_CANCEL",
  logout: "L_SUB_LOGOUT",
  switch: "L_SUB_SWITCH",
  recheck: "L_AI_RECHECK",
  disable: "L_SUB_DISABLE",
  enable: "L_SUB_ENABLE",
  checking: "L_SUB_CHECKING",
};

// F21 표: 상태 → [주 버튼, ⋯ 항목]. loginNeeded 는 이 카드 로그인이 실패했으면 주 버튼이 retry.
const TABLE: Record<State, [SubAct | null, SubAct[]]> = {
  connected: ["logout", ["switch", "recheck", "disable"]],
  loginNeeded: ["login", ["recheck", "disable"]],
  notInstalled: ["install", ["recheck", "disable"]],
  loggingIn: ["cancel", []],
  notSubscription: ["switch", ["logout", "recheck", "disable"]],
  freeBlocked: ["switch", ["logout", "recheck", "disable"]],
  checkFailed: ["recheck", ["disable"]],
  checking: ["checking", ["disable"]],
  disabled: ["enable", []],
};

// agy 는 로그인·로그아웃 없이 터미널 안내만(F12, 단계 7 실측 전).
const CLI_LOGIN: SubAct[] = ["login", "retry", "logout", "switch", "cancel"];

/** 구독 카드 한 줄의 주 버튼·`⋯` 항목(F21 T21.14). 꺼짐 규칙은 v0.1 SubCard 그대로:
 * 로그인·로그아웃·다른 계정은 저장 중이거나 어느 카드든 로그인 중이면, 취소는 시작 응답 전, 나머지는 저장 중이면 꺼짐(설치 안내는 늘 켬). */
export function subActions({ id, state, login, failed, starting, busy }: SubInput): SubActions {
  const shown: State = login === "this" ? "loggingIn" : state;
  const [main, menu] = TABLE[shown];
  const lock = busy || login === "other";
  const off: Partial<Record<SubAct, boolean>> = { install: false, checking: true, cancel: starting, login: lock, retry: lock, logout: lock, switch: lock };
  const can = (act: SubAct | null): act is SubAct =>
    act !== null && !(id === "agy" && CLI_LOGIN.includes(act)) && (act !== "cancel" || login === "this");
  const btn = (act: SubAct): SubBtn => ({ act, key: KEY[act], off: off[act] ?? busy });
  const first = shown === "loginNeeded" && failed ? "retry" : main;
  return { main: can(first) ? btn(first) : null, menu: menu.filter(can).map(btn) };
}
