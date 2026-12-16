// `@tauri-apps/api/core` 와 `@tauri-apps/plugin-log` 의 가짜(vite.config.ts alias 대상). src/ipc 가 쓰는 이름만 둔다.
import { handle, probe } from "./backend";

export type InvokeArgs = Record<string, unknown> | number[] | ArrayBuffer | Uint8Array;
export type InvokeOptions = { headers: HeadersInit };

export class Channel<T> {
  onmessage: (message: T) => void;

  constructor(onmessage: (message: T) => void = () => {}) {
    this.onmessage = onmessage;
  }
}

export const invoke = <T>(cmd: string, args?: InvokeArgs): Promise<T> => handle(cmd, args) as Promise<T>;

const logTo =
  (level: string) =>
  async (msg: string): Promise<void> => {
    probe.logs.push({ level, msg });
  };

export const error = logTo("error");
export const warn = logTo("warn");
export const info = logTo("info");
