import { invoke, type InvokeArgs } from "@tauri-apps/api/core";
import { error as logError } from "@tauri-apps/plugin-log";

export * as update from "./update";
export * as smoke from "./smoke";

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
 * 명령 호출의 유일한 통로. 실패는 `<명령> <code>` 한 줄을 JS 로그로 남긴 뒤 던진다.
 * 백엔드 AppError 형태면 AppError 로 감싸고, 아니면(명령 없음 등 예상 못 한 실패) 원래 값을 그대로 올린다.
 */
export async function call<T>(cmd: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    const appError = isAppErrorShape(e) ? new AppError(e.code, e.message, e.params, { cause: e }) : undefined;
    // 로그 실패가 원래 오류를 가리지 않도록 기다리지 않는다.
    void logError(`${cmd} ${appError?.code ?? "unexpected"}`);
    throw appError ?? e;
  }
}

export const app = {
  version: (): Promise<string> => call<string>("app_version"),
};
