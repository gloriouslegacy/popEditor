import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { error as logError } from "@tauri-apps/plugin-log";
import { AppError, app, fonts, smoke, update } from "./index";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-log", () => ({ error: vi.fn(() => Promise.resolve()) }));

const invokeMock = vi.mocked(invoke);
const logMock = vi.mocked(logError);

beforeEach(() => {
  invokeMock.mockReset();
  logMock.mockClear();
});

describe("update.check", () => {
  it.each([
    [{ status: "none" }],
    [{ status: "available", version: "1.2.3" }],
    [{ status: "failed" }],
  ])("백엔드 결과 %o 를 그대로 돌려준다", async (result) => {
    invokeMock.mockResolvedValueOnce(result);
    await expect(update.check()).resolves.toEqual(result);
    expect(invokeMock).toHaveBeenCalledWith("update_check", undefined);
    expect(logMock).not.toHaveBeenCalled();
  });
});

describe("update.install", () => {
  it("성공하면 resolve 하고 로그를 남기지 않는다", async () => {
    invokeMock.mockResolvedValueOnce(undefined);
    await expect(update.install()).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledWith("update_install", undefined);
    expect(logMock).not.toHaveBeenCalled();
  });

  it.each(["E_UPDATE_VERIFY", "E_UPDATE_DOWNLOAD"])("%s reject 를 AppError 로 던지고 명령·코드를 로그로 남긴다", async (code) => {
    const rejected = { code, message: "문구", params: { k: "v" } };
    invokeMock.mockRejectedValueOnce(rejected);
    const err = await update.install().catch((e: unknown) => e);
    expect(err).toBeInstanceOf(AppError);
    expect(err).toBeInstanceOf(Error);
    expect(err).toMatchObject({ code, message: "문구", params: { k: "v" }, cause: rejected });
    expect(logMock).toHaveBeenCalledExactlyOnceWith(`update_install ${code}`);
  });

  it("params 가 없는 reject 는 빈 params 로 감싼다", async () => {
    invokeMock.mockRejectedValueOnce({ code: "E_UPDATE_DOWNLOAD", message: "문구" });
    await expect(update.install()).rejects.toMatchObject({ code: "E_UPDATE_DOWNLOAD", params: {} });
  });

  it.each(["command update_install not found", { code: 1 }, null])(
    "백엔드 형태가 아닌 reject %o 는 AppError(E_IPC, {cmd}) 로 감싸고 E_IPC 로 로그를 남긴다",
    async (rejected) => {
      invokeMock.mockRejectedValueOnce(rejected);
      const err = await update.install().catch((e: unknown) => e);
      expect(err).toBeInstanceOf(AppError);
      expect(err).toMatchObject({ code: "E_IPC", params: { cmd: "update_install" }, cause: rejected });
      expect(logMock).toHaveBeenCalledExactlyOnceWith("update_install E_IPC");
    },
  );

  it("로그 호출이 실패해도 원래 AppError 를 던지고 처리 안 된 Promise 오류를 남기지 않는다", async () => {
    const logFailure = Promise.reject(new Error("log down"));
    const handled = vi.spyOn(logFailure, "catch");
    logMock.mockReturnValueOnce(logFailure);
    invokeMock.mockRejectedValueOnce({ code: "E_UPDATE_DOWNLOAD", message: "문구" });
    await expect(update.install()).rejects.toMatchObject({ code: "E_UPDATE_DOWNLOAD" });
    expect(handled).toHaveBeenCalledOnce();
  });
});

describe("smoke.ready", () => {
  it("screen·update 인자를 그대로 넘긴다", async () => {
    invokeMock.mockResolvedValueOnce(undefined);
    await smoke.ready({ screen: "home", update: "available:1.2.3" });
    expect(invokeMock).toHaveBeenCalledWith("smoke_ready", { screen: "home", update: "available:1.2.3" });
  });
});

describe("fonts.list", () => {
  it("T11.1 내장 2종 목록을 그대로 돌려준다", async () => {
    const families = [
      {
        family: "Pretendard",
        weights: [400, 500, 700, 900],
        source: "builtin",
        files: [{ weight: 400, asset: "builtin-fonts/Pretendard-Regular.otf" }],
      },
      { family: "Noto Sans KR", weights: [400, 700], source: "builtin", files: [] },
    ];
    invokeMock.mockResolvedValueOnce(families);
    await expect(fonts.list()).resolves.toEqual(families);
    expect(invokeMock).toHaveBeenCalledWith("fonts_list", undefined);
    expect(logMock).not.toHaveBeenCalled();
  });

  it("명령이 없으면 AppError(E_IPC) 로 던지고 로그를 남긴다", async () => {
    invokeMock.mockRejectedValueOnce("command fonts_list not found");
    await expect(fonts.list()).rejects.toMatchObject({ code: "E_IPC", params: { cmd: "fonts_list" } });
    expect(logMock).toHaveBeenCalledExactlyOnceWith("fonts_list E_IPC");
  });
});

describe("app.version", () => {
  it("app_version 결과를 돌려준다", async () => {
    invokeMock.mockResolvedValueOnce("0.0.1");
    await expect(app.version()).resolves.toBe("0.0.1");
    expect(invokeMock).toHaveBeenCalledWith("app_version", undefined);
  });
});
