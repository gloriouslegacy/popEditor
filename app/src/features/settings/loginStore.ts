import { useSyncExternalStore } from "react";
import { AppError, asAppError, settings } from "../../ipc";
import { reload, replaceOverview } from "./aiStore";

/**
 * 앱 전체에 하나뿐인 로그인(F12, 백엔드 `Logins` 와 같음). conn = 시작 요청부터 끝 이벤트까지 도는 연결.
 * step: starting(시작 요청 중) → started → url(인가 주소 받음). codeInput = 코드 붙여넣기 칸(CLI 연결만).
 * failed = 마지막 실패(시작 거부·끝 이벤트 failed·코드·취소 요청 실패)와 그 연결. 10분 마감은 백엔드가 `timedOut` 으로 알린다.
 */
export type LoginState = {
  conn: settings.LoginConn | null;
  step: "starting" | "started" | "url" | null;
  url: string | null;
  codeInput: boolean;
  sending: boolean;
  failed: { conn: settings.LoginConn; error: AppError } | null;
};

type EndEvent = Exclude<settings.LoginEvent, { type: "started" } | { type: "url" }>;

const IDLE: LoginState = { conn: null, step: null, url: null, codeInput: false, sending: false, failed: null };

let state = IDLE;
let session = 0;
let unsubscribe: (() => void) | null = null;
const listeners = new Set<() => void>();

function set(patch: Partial<LoginState>): void {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}

export function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const getLoginState = (): LoginState => state;

export function useLogin(): LoginState {
  return useSyncExternalStore(subscribe, getLoginState);
}

// 끝 이벤트 뒤 개요: finished 는 실린 값, 그 밖은 백엔드가 재확인을 마친 뒤 보내므로 다시 읽기만.
function end(e: EndEvent): void {
  const conn = state.conn as settings.LoginConn;
  unsubscribe?.();
  unsubscribe = null;
  const failed = e.type === "failed" ? { conn, error: new AppError(e.code, e.message, e.params) } : null;
  set({ ...IDLE, failed });
  if (e.type === "finished") replaceOverview(e.overview);
  else void reload();
}

function onEvent(id: number, e: settings.LoginEvent): void {
  if (id !== session || !state.conn) return;
  if (e.type === "started") set({ step: "started" });
  else if (e.type === "url") set({ step: "url", url: e.url });
  else end(e);
}

/** 도는 로그인이 있으면 부르지 않고 false(백엔드도 E_TOO_MANY). 시작 요청이 받아들여졌을 때만 true. */
export async function start(conn: settings.LoginConn, switchAccount: boolean): Promise<boolean> {
  if (state.conn) return false;
  const id = ++session;
  set({ ...IDLE, conn, step: "starting", codeInput: conn !== "openrouter" });
  try {
    const off = await settings.login(conn, switchAccount, (e) => onEvent(id, e));
    // 끝 이벤트가 시작 응답보다 먼저 올 수 있다: 이미 끝났으면 여기서 끊는다.
    if (id === session && state.conn) unsubscribe = off;
    else off();
    return true;
  } catch (e) {
    set({ ...IDLE, failed: { conn, error: asAppError(e, "settings_login") } });
    return false;
  }
}

/** 프로세스 종료를 요청한다. 상태는 `cancelled` 끝 이벤트에서 정리된다. */
export async function cancel(): Promise<void> {
  const conn = state.conn;
  if (!conn) return;
  try {
    await settings.loginCancel(conn);
  } catch (e) {
    const error = asAppError(e, "settings_login_cancel");
    if (state.conn === conn) set({ failed: { conn, error } });
  }
}

/** 브라우저가 보여 준 코드를 CLI 로그인에 넘긴다(앞뒤 공백만 뗌, 형식 검사는 백엔드). 코드는 상태에 남기지 않는다. */
export async function submitCode(code: string): Promise<boolean> {
  const conn = state.conn;
  if ((conn !== "claude" && conn !== "codex") || state.sending) return false;
  const id = session;
  set({ sending: true, failed: null });
  try {
    await settings.loginCode(conn, code.trim());
    if (id === session && state.conn) set({ sending: false });
    return true;
  } catch (e) {
    const error = asAppError(e, "settings_login_code");
    if (id === session && state.conn) set({ sending: false, failed: { conn, error } });
    return false;
  }
}
