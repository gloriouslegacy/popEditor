import { beforeEach, describe, expect, it, vi } from "vitest";
import type { settings } from "../../ipc";
import { makeOverview } from "../../ipc/overview.testkit";

const m = vi.hoisted(() => ({
  get: vi.fn(),
  login: vi.fn(),
  loginCancel: vi.fn(),
  loginCode: vi.fn(),
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
}));

const BEFORE = makeOverview();
const AFTER = makeOverview({ default: "codex" });

type OnEvent = (e: settings.LoginEvent) => void;

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. */
async function fresh() {
  vi.resetModules();
  const login = await import("./loginStore");
  const ai = await import("./aiStore");
  const { AppError } = await import("../../ipc");
  m.get.mockResolvedValueOnce(BEFORE);
  await ai.load();
  return { ...login, ai, AppError };
}

/** start 를 불러 둔 상태와 이벤트 보내기·구독 해제 모의. */
async function started(conn: settings.LoginConn = "claude") {
  const s = await fresh();
  const off = vi.fn();
  let emit!: OnEvent;
  m.login.mockImplementationOnce(async (_c: string, _s: boolean, on: OnEvent) => {
    emit = on;
    return off;
  });
  expect(await s.start(conn, false)).toBe(true);
  return { ...s, off, emit };
}

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

describe("T12.4 로그인 흐름(화면 몫)", () => {
  it("시작 → 진행 상태, started·url 이벤트가 단계를 바꾼다", async () => {
    const s = await fresh();
    let emit!: OnEvent;
    let resolve!: (off: () => void) => void;
    m.login.mockImplementationOnce((_c: string, _s: boolean, on: OnEvent) => {
      emit = on;
      return new Promise((r) => (resolve = r));
    });
    const p = s.start("claude", true);
    expect(m.login).toHaveBeenCalledWith("claude", true, expect.any(Function));
    expect(s.getLoginState()).toMatchObject({ conn: "claude", step: "starting", codeInput: true, failed: null });
    resolve(vi.fn());
    expect(await p).toBe(true);
    emit({ type: "started" });
    expect(s.getLoginState().step).toBe("started");
    emit({ type: "url", url: "https://claude.ai/oauth" });
    expect(s.getLoginState()).toMatchObject({ conn: "claude", step: "url", url: "https://claude.ai/oauth" });
  });

  it("OpenRouter 는 코드 붙여넣기 칸이 없다", async () => {
    const s = await started("openrouter");
    expect(s.getLoginState()).toMatchObject({ conn: "openrouter", codeInput: false });
  });

  it("도는 로그인이 있으면 두 번째 start 는 false·ipc 호출 없음", async () => {
    const s = await started("claude");
    expect(await s.start("codex", false)).toBe(false);
    expect(m.login).toHaveBeenCalledTimes(1);
    expect(s.getLoginState().conn).toBe("claude");
  });

  it("취소 → loginCancel 호출, cancelled 이벤트에서 상태 정리·구독 해제·개요 다시 읽기", async () => {
    const s = await started("codex");
    m.loginCancel.mockResolvedValueOnce(undefined);
    await s.cancel();
    expect(m.loginCancel).toHaveBeenCalledExactlyOnceWith("codex");
    expect(s.getLoginState().conn).toBe("codex");
    m.get.mockResolvedValueOnce(AFTER);
    s.emit({ type: "cancelled" });
    expect(s.getLoginState()).toMatchObject({ conn: null, step: null, failed: null });
    expect(s.off).toHaveBeenCalledTimes(1);
    await vi.waitFor(() => expect(s.ai.getAiState().overview).toBe(AFTER));
  });

  it("finished 는 실린 개요로 바꾸고 다시 읽지 않는다", async () => {
    const s = await started();
    s.emit({ type: "finished", overview: AFTER });
    expect(s.getLoginState().conn).toBeNull();
    expect(s.off).toHaveBeenCalledTimes(1);
    expect(s.ai.getAiState().overview).toBe(AFTER);
    expect(m.get).toHaveBeenCalledTimes(1);
  });

  it("failed 는 그 연결의 AppError 를 남기고 개요를 다시 읽는다", async () => {
    const s = await started("claude");
    m.get.mockResolvedValueOnce(AFTER);
    s.emit({ type: "failed", code: "E_LOGIN", message: "settings_login E_LOGIN", params: { provider: "Claude" } });
    const { conn, failed } = s.getLoginState();
    expect(conn).toBeNull();
    expect(failed?.conn).toBe("claude");
    expect(failed?.error).toBeInstanceOf(s.AppError);
    expect(failed?.error.code).toBe("E_LOGIN");
    expect(failed?.error.params).toEqual({ provider: "Claude" });
    expect(s.off).toHaveBeenCalledTimes(1);
    await vi.waitFor(() => expect(s.ai.getAiState().overview).toBe(AFTER));
  });

  it("10분 마감은 백엔드 timedOut 으로만 끝나고(화면 타이머 없음) 오류 없이 정리된다", async () => {
    vi.useFakeTimers();
    try {
      const s = await started("codex");
      vi.advanceTimersByTime(11 * 60 * 1000);
      expect(s.getLoginState().conn).toBe("codex");
      m.get.mockResolvedValueOnce(AFTER);
      s.emit({ type: "timedOut" });
      expect(s.getLoginState()).toMatchObject({ conn: null, failed: null });
      expect(m.loginCancel).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  it("끝 이벤트가 시작 응답보다 먼저 오면 응답 뒤에 구독을 끊는다", async () => {
    const s = await fresh();
    const off = vi.fn();
    m.login.mockImplementationOnce(async (_c: string, _s: boolean, on: OnEvent) => {
      on({ type: "finished", overview: AFTER });
      return off;
    });
    expect(await s.start("claude", false)).toBe(true);
    expect(off).toHaveBeenCalledTimes(1);
    expect(s.getLoginState().conn).toBeNull();
  });

  it("끝난 뒤 온 이벤트는 무시하고 다시 시작할 수 있다", async () => {
    const s = await started("claude");
    s.emit({ type: "finished", overview: AFTER });
    s.emit({ type: "url", url: "https://claude.ai/late" });
    expect(s.getLoginState()).toMatchObject({ conn: null, url: null });
    m.login.mockResolvedValueOnce(vi.fn());
    expect(await s.start("claude", false)).toBe(true);
    expect(s.getLoginState().conn).toBe("claude");
  });

  it("시작 거부(E_TOO_MANY)면 진행 상태 없이 실패를 남긴다", async () => {
    const s = await fresh();
    m.login.mockRejectedValueOnce(new s.AppError("E_TOO_MANY", "settings_login E_TOO_MANY", { field: "login", n: "1" }));
    expect(await s.start("codex", false)).toBe(false);
    expect(s.getLoginState()).toMatchObject({ conn: null, step: null });
    expect(s.getLoginState().failed?.error.code).toBe("E_TOO_MANY");
    expect(s.getLoginState().failed?.conn).toBe("codex");
  });

  it("취소 요청 실패는 진행 상태를 두고 실패를 남긴다", async () => {
    const s = await started("claude");
    m.loginCancel.mockRejectedValueOnce(new s.AppError("E_IPC", "settings_login_cancel E_IPC", { cmd: "settings_login_cancel" }));
    await s.cancel();
    expect(s.getLoginState().conn).toBe("claude");
    expect(s.getLoginState().failed?.error.code).toBe("E_IPC");
  });
});

describe("코드 붙여넣기", () => {
  it("CLI 로그인 중이면 앞뒤 공백을 떼어 넘기고, 코드는 상태에 남지 않는다", async () => {
    const s = await started("claude");
    m.loginCode.mockResolvedValueOnce(undefined);
    expect(await s.submitCode("  abc#123  ")).toBe(true);
    expect(m.loginCode).toHaveBeenCalledExactlyOnceWith("claude", "abc#123");
    expect(s.getLoginState()).toMatchObject({ conn: "claude", sending: false, failed: null });
    expect(JSON.stringify(s.getLoginState())).not.toContain("abc#123");
  });

  it("실패(E_FORMAT)면 로그인은 계속, 실패를 남긴다", async () => {
    const s = await started("codex");
    m.loginCode.mockRejectedValueOnce(new s.AppError("E_FORMAT", "settings_login_code E_FORMAT", { field: "code" }));
    expect(await s.submitCode("a b")).toBe(false);
    expect(s.getLoginState()).toMatchObject({ conn: "codex", sending: false });
    expect(s.getLoginState().failed?.error.code).toBe("E_FORMAT");
  });

  it("OpenRouter·로그인 없음이면 false·ipc 호출 없음", async () => {
    const idle = await fresh();
    expect(await idle.submitCode("abc")).toBe(false);
    const s = await started("openrouter");
    expect(await s.submitCode("abc")).toBe(false);
    expect(m.loginCode).not.toHaveBeenCalled();
  });
});
