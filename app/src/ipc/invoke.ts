import { invoke, type InvokeArgs, type InvokeOptions } from "@tauri-apps/api/core";
import { error as logError } from "@tauri-apps/plugin-log";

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

/**
 * 명령 호출의 유일한 통로. 실패는 `<명령> <code>` 한 줄을 JS 로그로 남긴 뒤 AppError 로 던진다.
 * 백엔드 형태가 아닌 reject(명령 없음 등)는 `E_IPC`(params `{cmd}`)로 감싸고 원래 값은 cause 에 둔다.
 * 화면 문구는 ui `formatError(code, params)` 가 카탈로그에서 만든다 — message 는 진단용.
 * raw 바이트 명령은 args 에 `Uint8Array`, 메타데이터는 options.headers 로 넘긴다.
 */
export async function call<T>(cmd: string, args?: InvokeArgs, options?: InvokeOptions): Promise<T> {
  try {
    return await invoke<T>(cmd, args, options);
  } catch (e) {
    const appError = isAppErrorShape(e)
      ? new AppError(e.code, e.message, e.params, { cause: e })
      : new AppError("E_IPC", `${cmd} E_IPC`, { cmd }, { cause: e });
    // 로그 실패가 원래 오류를 가리거나 처리 안 된 Promise 오류로 새지 않게 기다리지 않고 삼킨다.
    logError(`${cmd} ${appError.code}`).catch(() => {});
    throw appError;
  }
}
