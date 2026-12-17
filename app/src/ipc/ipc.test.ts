import { afterEach, describe, expect, it, vi } from "vitest";
import { infoMock, invokeMock, logMock, warnMock } from "./ipc.testkit";
import { AppError, app, asAppError, assetUrl, log, settings, smoke, toAppError, update } from "./index";
import { makeOverview } from "./overview.testkit";

describe("log", () => {
  it.each([
    ["error", logMock],
    ["warn", warnMock],
    ["info", infoMock],
  ] as const)("log.%s 는 같은 레벨 플러그인 함수로 한 줄만 보낸다", (level, mock) => {
    log[level]("presets_list E_IPC");
    expect(mock).toHaveBeenCalledExactlyOnceWith("presets_list E_IPC");
    expect(logMock.mock.calls.length + warnMock.mock.calls.length + infoMock.mock.calls.length).toBe(1);
  });

  it.each([
    ["error", logMock],
    ["warn", warnMock],
    ["info", infoMock],
  ] as const)("log.%s 는 플러그인 실패를 삼키고 던지지 않는다", (level, mock) => {
    const failure = Promise.reject(new Error("log down"));
    const handled = vi.spyOn(failure, "catch");
    mock.mockReturnValueOnce(failure);
    expect(() => log[level]("x")).not.toThrow();
    expect(handled).toHaveBeenCalledOnce();
  });
});

describe("toAppError", () => {
  it("AppError 는 그대로 돌려준다", () => {
    const err = new AppError("E_DUP_NAME", "presets_save E_DUP_NAME", { name: "a" });
    expect(toAppError(err, "presets")).toBe(err);
  });

  it("백엔드 형태는 같은 code·message·params 로 감싸고 원래 값은 cause", () => {
    const raw = { code: "E_FILE_TYPE", message: "문구", params: { file: "a.woff" } };
    const err = toAppError(raw, "fonts_upload");
    expect(err).toBeInstanceOf(AppError);
    expect(err).toMatchObject({ code: "E_FILE_TYPE", message: "문구", params: { file: "a.woff" }, cause: raw });
  });

  it.each([new TypeError("boom"), "command x not found", { code: 1 }, null, undefined])(
    "AppError 형태가 아닌 %o 는 E_IPC({cmd}) 이고 원래 값은 cause",
    (raw) => {
      const err = toAppError(raw, "settings");
      expect(err).toBeInstanceOf(AppError);
      expect(err).toMatchObject({ code: "E_IPC", message: "settings E_IPC", params: { cmd: "settings" } });
      expect(err.cause).toBe(raw);
    },
  );

  it("로그를 남기지 않는다", () => {
    toAppError("x", "settings");
    expect(logMock).not.toHaveBeenCalled();
  });
});

describe("asAppError", () => {
  it("AppError 는 그대로 돌려주고 로그하지 않는다", () => {
    const err = new AppError("E_DUP_NAME", "presets_save E_DUP_NAME", {});
    expect(asAppError(err, "projects")).toBe(err);
    expect(logMock).not.toHaveBeenCalled();
  });

  it.each([
    [undefined, "projects E_IPC"],
    ["generate", "generate projects E_IPC"],
  ])("AppError 가 아니면 E_IPC({cmd}) 이고 ERROR 한 줄 (scope %s)", (scope, line) => {
    const err = asAppError(new TypeError("boom"), "projects", scope);
    expect(err).toMatchObject({ code: "E_IPC", params: { cmd: "projects" } });
    expect(logMock).toHaveBeenCalledExactlyOnceWith(line);
  });
});

describe("update.check", () => {
  it.each([
    [{ status: "none" }],
    [{ status: "available", version: "1.2.3" }],
    [{ status: "failed" }],
  ])("백엔드 결과 %o 를 그대로 돌려준다", async (result) => {
    invokeMock.mockResolvedValueOnce(result);
    await expect(update.check()).resolves.toEqual(result);
    expect(invokeMock).toHaveBeenCalledWith("update_check", undefined, undefined);
    expect(logMock).not.toHaveBeenCalled();
  });
});

describe("update.install", () => {
  it("성공하면 resolve 하고 로그를 남기지 않는다", async () => {
    invokeMock.mockResolvedValueOnce(undefined);
    await expect(update.install()).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledWith("update_install", undefined, undefined);
    expect(logMock).not.toHaveBeenCalled();
  });

  it.each(["E_UPDATE_VERIFY", "E_UPDATE_DOWNLOAD"])("%s reject 를 AppError 로 던지고 다시 로그하지 않는다(백엔드가 남김)", async (code) => {
    const rejected = { code, message: "문구", params: { k: "v" } };
    invokeMock.mockRejectedValueOnce(rejected);
    const err = await update.install().catch((e: unknown) => e);
    expect(err).toBeInstanceOf(AppError);
    expect(err).toBeInstanceOf(Error);
    expect(err).toMatchObject({ code, message: "문구", params: { k: "v" }, cause: rejected });
    expect(logMock).not.toHaveBeenCalled();
    expect(warnMock).not.toHaveBeenCalled();
    expect(infoMock).not.toHaveBeenCalled();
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
    invokeMock.mockRejectedValueOnce("command update_install not found");
    await expect(update.install()).rejects.toMatchObject({ code: "E_IPC" });
    expect(handled).toHaveBeenCalledOnce();
  });
});

describe("smoke.ready", () => {
  it("screen·update 인자를 그대로 넘긴다", async () => {
    invokeMock.mockResolvedValueOnce(undefined);
    await smoke.ready({ screen: "home", update: "available:1.2.3" });
    expect(invokeMock).toHaveBeenCalledWith("smoke_ready", { screen: "home", update: "available:1.2.3" }, undefined);
  });
});

describe("settings", () => {
  const KEY = "sk-MARKER-7f3c9e1d-9f3a";

  it.each([
    ["get", () => settings.get(), "settings_get", undefined],
    ["recheck", () => settings.recheck(), "settings_recheck", undefined],
    ["saveKey", () => settings.saveKey("claude", KEY), "settings_save_key", { id: "claude", key: KEY }],
    ["removeKey", () => settings.removeKey("claude"), "settings_delete_key", { id: "claude" }],
    ["setModel", () => settings.setModel("claude", null, "high"), "settings_set_model", { provider: "claude", model: null, effort: "high" }],
    ["setDefault", () => settings.setDefault("claude"), "settings_set_default", { provider: "claude" }],
    ["setDefault", () => settings.setDefault(null), "settings_set_default", { provider: null }],
    ["refreshModels", () => settings.refreshModels("openai"), "settings_refresh_models", { provider: "openai" }],
    ["usage", () => settings.usage("codex", true), "settings_usage", { provider: "codex", force: true }],
    [
      "setUsage",
      () => settings.setUsage({ subUsage: false, usageDisplay: "remaining", usageFormat: "verbose", usageHidden: ["agy"] }),
      "settings_set_usage",
      { subUsage: false, usageDisplay: "remaining", usageFormat: "verbose", usageHidden: ["agy"] },
    ],
    ["openLink", () => settings.openLink("usage:anthropic"), "settings_open_link", { target: "usage:anthropic" }],
    ["setEnabled", () => settings.setEnabled("agy", false), "settings_set_enabled", { provider: "agy", enabled: false }],
    [
      "setGeneral",
      () => settings.setGeneral({ theme: "dark", chatFont: "large", spellcheck: false, autoUpdate: true, language: "en" }),
      "settings_set_general",
      { theme: "dark", chatFont: "large", spellcheck: false, autoUpdate: true, language: "en" },
    ],
    ["loginCancel", () => settings.loginCancel("openrouter"), "settings_login_cancel", { provider: "openrouter" }],
    ["loginCode", () => settings.loginCode("claude", "abc#123"), "settings_login_code", { provider: "claude", code: "abc#123" }],
    ["logout", () => settings.logout("codex"), "settings_logout", { provider: "codex" }],
  ])("%s 는 %s 명령에 인자를 그대로 넘기고 결과를 돌려준다", async (_name, fn, cmd, args) => {
    const result = { marker: cmd };
    invokeMock.mockResolvedValueOnce(result);
    await expect(fn()).resolves.toBe(result);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith(cmd, args, undefined);
    expect(logMock).not.toHaveBeenCalled();
  });

  it.each([
    [{ code: "E_KEYSTORE", message: "settings_save_key E_KEYSTORE", params: { provider: "claude" } }, "E_KEYSTORE", []],
    ["command settings_save_key not found", "E_IPC", [["settings_save_key E_IPC"]]],
  ])("saveKey 실패 %o 는 E_IPC 만 명령·코드로 로그하고 로그·오류에 키가 없다", async (rejected, code, logged) => {
    invokeMock.mockRejectedValueOnce(rejected);
    const err = await settings.saveKey("claude", KEY).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(AppError);
    expect(err).toMatchObject({ code });
    expect(logMock.mock.calls).toEqual(logged);
    expect(JSON.stringify(logMock.mock.calls)).not.toContain(KEY);
    const { message, params } = err as AppError;
    expect(JSON.stringify({ message, params })).not.toContain(KEY);
  });

  it("get 은 백엔드가 보낸 general·disabled·connBadge·keyLocked 칸을 그대로 돌려준다", async () => {
    const reply = makeOverview({
      general: { theme: "light", chatFont: "small", spellcheck: false, autoUpdate: false, language: "ko" },
      disabled: ["codex"],
      connBadge: { state: "checking", dots: [{ id: "agy", lamp: "blue" }, { id: "claude", lamp: "red" }, { id: "codex", lamp: "gray" }] },
      keyLocked: true,
      modelsFailed: ["openrouter"],
    });
    invokeMock.mockResolvedValueOnce(structuredClone(reply));
    await expect(settings.get()).resolves.toEqual(reply);
  });

  it("login 은 settings_login 에 provider·switchAccount·Channel 을 넘기고, unsubscribe 뒤로는 이벤트가 오지 않는다", async () => {
    invokeMock.mockResolvedValueOnce(null);
    const onEvent = vi.fn();
    const unsubscribe = await settings.login("claude", true, onEvent);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith(
      "settings_login",
      { provider: "claude", switchAccount: true, onEvent: expect.anything() },
      undefined,
    );
    const channel = (invokeMock.mock.calls[0][1] as { onEvent: { onmessage: (e: settings.LoginEvent) => void } }).onEvent;
    const url: settings.LoginEvent = { type: "url", url: "https://claude.ai/oauth" };
    channel.onmessage(url);
    expect(onEvent).toHaveBeenCalledExactlyOnceWith(url);
    unsubscribe();
    channel.onmessage({ type: "timedOut" });
    expect(onEvent).toHaveBeenCalledOnce();
  });
});

describe("assetUrl", () => {
  const KEY = `${"ab12".repeat(16)}.svg`;
  const asUserAgent = (ua: string) => vi.spyOn(navigator, "userAgent", "get").mockReturnValue(ua);
  afterEach(() => vi.restoreAllMocks());

  it("Windows 는 http://popasset.localhost, 그 밖은 popasset://localhost — 영역·키를 인코딩하지 않는다", () => {
    asUserAgent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/120");
    expect(assetUrl("preset", KEY)).toBe(`http://popasset.localhost/preset/${KEY}`);
    expect(assetUrl("project/0123456789abcdef", KEY)).toBe(`http://popasset.localhost/project/0123456789abcdef/${KEY}`);
    asUserAgent("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)");
    expect(assetUrl("fonts", `${"0".repeat(64)}.ttf`)).toBe(`popasset://localhost/fonts/${"0".repeat(64)}.ttf`);
  });

  it.each([`${"AB12".repeat(16)}.png`, `${"ab12".repeat(16)}.gif`, "a.png", `../${KEY}`, `${KEY}/x`])("키 형식 밖 %s 은 E_FORMAT 으로 던진다", (key) => {
    expect(() => assetUrl("preset", key)).toThrow(expect.objectContaining({ code: "E_FORMAT" }));
  });

  it("builtin-fonts 는 내장 파일 이름을 받는다, 다른 영역은 파일 이름을 받지 않는다", () => {
    expect(assetUrl("builtin-fonts", "Pretendard-Regular.otf")).toBe("popasset://localhost/builtin-fonts/Pretendard-Regular.otf");
    expect(assetUrl("builtin-fonts", "NotoSansKR_700.ttf")).toBe("popasset://localhost/builtin-fonts/NotoSansKR_700.ttf");
    expect(() => assetUrl("fonts", "Pretendard-Regular.otf")).toThrow(expect.objectContaining({ code: "E_FORMAT" }));
  });

  it.each(["../x.otf", "a/b.otf", "logo.svg", "a..otf", ".x.otf"])("builtin-fonts 이름 밖 %s 은 E_FORMAT 으로 던진다", (key) => {
    expect(() => assetUrl("builtin-fonts", key)).toThrow(expect.objectContaining({ code: "E_FORMAT" }));
  });
});

describe("app.version", () => {
  it("app_version 결과를 돌려준다", async () => {
    invokeMock.mockResolvedValueOnce("0.0.1");
    await expect(app.version()).resolves.toBe("0.0.1");
    expect(invokeMock).toHaveBeenCalledWith("app_version", undefined, undefined);
  });
});

describe("app.notices", () => {
  it("app_notices 결과를 돌려준다", async () => {
    invokeMock.mockResolvedValueOnce("MIT License");
    await expect(app.notices()).resolves.toBe("MIT License");
    expect(invokeMock).toHaveBeenCalledWith("app_notices", undefined, undefined);
  });

  it("백엔드 오류를 AppError 로 그대로 던진다", async () => {
    const err = { code: "E_FILE_BROKEN", message: "m", params: { file: "THIRD-PARTY-NOTICES.txt" } };
    invokeMock.mockRejectedValueOnce(err);
    await expect(app.notices()).rejects.toMatchObject({ code: "E_FILE_BROKEN", params: err.params });
  });
});
