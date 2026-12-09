// ipc 테스트 공용 모의: 테스트 파일이 "./index" 보다 먼저 import 해야 vi.mock 이 적용된다.
import { beforeEach, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { error as logError, info as logInfo, warn as logWarn } from "@tauri-apps/plugin-log";

// Channel 대역: 실제 Channel 은 Tauri 내부 콜백 등록이 필요하다. 백엔드 메시지는 테스트가 onmessage 를 직접 불러 흉내 낸다.
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class {
    onmessage: (m: unknown) => void;
    constructor(onmessage: (m: unknown) => void = () => {}) {
      this.onmessage = onmessage;
    }
  },
}));
vi.mock("@tauri-apps/plugin-log", () => ({
  error: vi.fn(() => Promise.resolve()),
  warn: vi.fn(() => Promise.resolve()),
  info: vi.fn(() => Promise.resolve()),
}));

export const invokeMock = vi.mocked(invoke);
export const logMock = vi.mocked(logError);
export const warnMock = vi.mocked(logWarn);
export const infoMock = vi.mocked(logInfo);

beforeEach(() => {
  invokeMock.mockReset();
  logMock.mockClear();
  warnMock.mockClear();
  infoMock.mockClear();
});
