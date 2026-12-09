import { invoke, type InvokeArgs, type InvokeOptions } from "@tauri-apps/api/core";
import { error as logError, info as logInfo, warn as logWarn } from "@tauri-apps/plugin-log";

/** 백엔드 명령 실패. 백엔드 reject `{ code, message, params }`(baseline D6)를 그대로 담는다. */
export class AppError extends Error {
  readonly code: string;
  readonly params: Record<string, string>;

  constructor(code: string, message: string, params: Record<string, string> = {}, options?: ErrorOptions) {
    super(message, options);
    this.name = "AppError";
    this.code = code;
    this.params = params;
  }
}

function isAppErrorShape(v: unknown): v is { code: string; message: string; params?: Record<string, string> } {
  if (typeof v !== "object" || v === null) return false;
  const o = v as Record<string, unknown>;
  return typeof o.code === "string" && typeof o.message === "string";
}

// 로그 실패가 원래 오류를 가리거나 처리 안 된 Promise 오류로 새지 않게 기다리지 않고 삼킨다.
const swallow = (p: Promise<void>): void => {
  p.catch(() => {});
};

/** 화면 쪽 앱 로그의 유일한 통로(D6-1). 키·절대 경로는 넣지 않는다. */
export const log = {
  error: (msg: string): void => swallow(logError(msg)),
  warn: (msg: string): void => swallow(logWarn(msg)),
  info: (msg: string): void => swallow(logInfo(msg)),
};

/**
 * 잡은 값을 AppError 로. AppError 는 그대로, 백엔드 형태 `{code,message,params}` 는 감싸고,
 * 그 밖(명령 없음·버그 등)은 `E_IPC`(params `{cmd}`) — 원래 값은 cause 에 둔다.
 */
export function toAppError(e: unknown, cmd: string): AppError {
  if (e instanceof AppError) return e;
  return isAppErrorShape(e)
    ? new AppError(e.code, e.message, e.params, { cause: e })
    : new AppError("E_IPC", `${cmd} E_IPC`, { cmd }, { cause: e });
}

/**
 * 화면이 잡은 값을 AppError 로(`toAppError`). 바뀐 값(AppError 가 아니던 버그 등)만 `[scope ]<cmd> E_IPC` ERROR 한 줄 —
 * `call` 을 거친 AppError 는 이미 남겨졌으므로 다시 남기지 않는다(D6-1).
 */
export function asAppError(e: unknown, cmd: string, scope?: string): AppError {
  const err = toAppError(e, cmd);
  if (err !== e) log.error(`${scope ? `${scope} ` : ""}${cmd} E_IPC`);
  return err;
}

/**
 * 명령 호출의 유일한 통로. 실패는 AppError 로 던진다(`toAppError`).
 * 백엔드 형태 오류는 백엔드 종단이 이미 남겼으므로 다시 로그하지 않고, E_IPC 만 `<명령> E_IPC` ERROR 한 줄(D6-1).
 * 화면 문구는 ui `formatError(code, params)` 가 카탈로그에서 만든다 — message 는 진단용.
 * raw 바이트 명령은 args 에 `Uint8Array`, 메타데이터는 options.headers 로 넘긴다.
 */
export async function call<T>(cmd: string, args?: InvokeArgs, options?: InvokeOptions): Promise<T> {
  try {
    return await invoke<T>(cmd, args, options);
  } catch (e) {
    if (!isAppErrorShape(e)) log.error(`${cmd} E_IPC`);
    throw toAppError(e, cmd);
  }
}
