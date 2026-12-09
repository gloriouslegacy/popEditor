import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { error as logError, info as logInfo, warn as logWarn } from "@tauri-apps/plugin-log";
import type { Design, Preset } from "../domain";
import { AppError, app, assetUrl, assets, fonts, jobs, log, presets, projects, settings, smoke, templates, toAppError, update, type JobEvent } from "./index";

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

const invokeMock = vi.mocked(invoke);
const logMock = vi.mocked(logError);
const warnMock = vi.mocked(logWarn);
const infoMock = vi.mocked(logInfo);

beforeEach(() => {
  invokeMock.mockReset();
  logMock.mockClear();
  warnMock.mockClear();
  infoMock.mockClear();
});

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
    expect(invokeMock).toHaveBeenCalledWith("fonts_list", undefined, undefined);
    expect(logMock).not.toHaveBeenCalled();
  });

  it("명령이 없으면 AppError(E_IPC) 로 던지고 로그를 남긴다", async () => {
    invokeMock.mockRejectedValueOnce("command fonts_list not found");
    await expect(fonts.list()).rejects.toMatchObject({ code: "E_IPC", params: { cmd: "fonts_list" } });
    expect(logMock).toHaveBeenCalledExactlyOnceWith("fonts_list E_IPC");
  });
});

const MB = 1024 * 1024;
/** 내용 없이 size 만 큰 File — 크기 사전 거름 검사용. */
const sizedFile = (name: string, size: number): File => {
  const file = new File([], name);
  Object.defineProperty(file, "size", { value: size });
  return file;
};

describe("fonts.upload", () => {
  it("T11.2 바이트 본문과 인코딩된 파일 이름(한글·공백) 헤더를 넘기고 overwrite 헤더는 없다", async () => {
    const result = { status: "saved", family: "BrandSans", weight: 700 };
    invokeMock.mockResolvedValueOnce(result);
    await expect(fonts.upload(new File([new Uint8Array([1, 2, 3])], "브랜드 폰트.otf"))).resolves.toEqual(result);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("fonts_upload", new Uint8Array([1, 2, 3]), {
      headers: { "x-file-name": "%EB%B8%8C%EB%9E%9C%EB%93%9C%20%ED%8F%B0%ED%8A%B8.otf" },
    });
  });

  it("overwrite 면 x-overwrite: 1 헤더를 더한다", async () => {
    invokeMock.mockResolvedValueOnce({ status: "saved", family: "A", weight: 400 });
    await fonts.upload(new File([new Uint8Array([9])], "a.ttf"), true);
    expect(invokeMock).toHaveBeenCalledWith("fonts_upload", new Uint8Array([9]), {
      headers: { "x-file-name": "a.ttf", "x-overwrite": "1" },
    });
  });

  it("30MB 는 보내고, 초과면 백엔드를 부르지 않고 E_FILE_SIZE(limit \"30\") 로 거부한다", async () => {
    invokeMock.mockResolvedValueOnce({ status: "saved", family: "A", weight: 400 });
    await fonts.upload(sizedFile("ok.ttf", 30 * MB));
    expect(invokeMock).toHaveBeenCalledOnce();
    invokeMock.mockClear();
    const err = await fonts.upload(sizedFile("큰 폰트.ttf", 30 * MB + 1)).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(AppError);
    expect(err).toMatchObject({ code: "E_FILE_SIZE", params: { file: "큰 폰트.ttf", limit: "30" } });
    expect(invokeMock).not.toHaveBeenCalled();
    expect(infoMock).toHaveBeenCalledExactlyOnceWith("fonts_upload E_FILE_SIZE");
    expect(logMock).not.toHaveBeenCalled();
    expect(JSON.stringify(infoMock.mock.calls)).not.toContain("큰 폰트");
  });

  it("T11.3 백엔드 E_FILE_TYPE reject 를 AppError 로 전달하고 다시 로그하지 않는다", async () => {
    invokeMock.mockRejectedValueOnce({ code: "E_FILE_TYPE", message: "문구", params: { file: "a.woff" } });
    await expect(fonts.upload(new File([], "a.woff"))).rejects.toMatchObject({ code: "E_FILE_TYPE", params: { file: "a.woff" } });
    expect(logMock).not.toHaveBeenCalled();
    expect(infoMock).not.toHaveBeenCalled();
  });
});

describe("fonts.remove", () => {
  it("fonts_delete 에 family·weight 를 넘긴다", async () => {
    invokeMock.mockResolvedValueOnce(null);
    await expect(fonts.remove("BrandSans", 700)).resolves.toBeNull();
    expect(invokeMock).toHaveBeenCalledWith("fonts_delete", { family: "BrandSans", weight: 700 }, undefined);
  });

  it("E_READONLY reject 를 전달하고 다시 로그하지 않는다", async () => {
    invokeMock.mockRejectedValueOnce({ code: "E_READONLY", message: "문구" });
    await expect(fonts.remove("Pretendard", 400)).rejects.toMatchObject({ code: "E_READONLY" });
    expect(logMock).not.toHaveBeenCalled();
  });
});

describe("presets", () => {
  const preset = { v: 1, id: "", name: "본관 1F 세로", w: 1080, h: 1920 } as unknown as Preset;

  it.each([
    ["list", () => presets.list(), "presets_list", undefined],
    ["get", () => presets.get("0123456789abcdef"), "presets_get", { id: "0123456789abcdef" }],
    ["save", () => presets.save(preset), "presets_save", { preset }],
    ["duplicate", () => presets.duplicate("0123456789abcdef"), "presets_duplicate", { id: "0123456789abcdef" }],
    ["remove", () => presets.remove("0123456789abcdef"), "presets_delete", { id: "0123456789abcdef" }],
    ["validate", () => presets.validate(preset), "presets_validate", { preset }],
  ])("%s 는 %s 명령에 인자를 그대로 넘기고 결과를 돌려준다", async (_name, fn, cmd, args) => {
    const result = { marker: cmd };
    invokeMock.mockResolvedValueOnce(result);
    await expect(fn()).resolves.toBe(result);
    expect(invokeMock).toHaveBeenCalledWith(cmd, args, undefined);
  });

  it("T3.3 E_DUP_NAME reject 를 AppError 로 전달하고 다시 로그하지 않는다", async () => {
    invokeMock.mockRejectedValueOnce({ code: "E_DUP_NAME", message: "문구", params: { name: "본관 1F 세로" } });
    await expect(presets.save(preset)).rejects.toMatchObject({ code: "E_DUP_NAME", params: { name: "본관 1F 세로" } });
    expect(logMock).not.toHaveBeenCalled();
  });

  it("addLogo 는 바이트 본문과 인코딩된 파일 이름(한글·공백) 헤더를 넘긴다", async () => {
    invokeMock.mockResolvedValueOnce({ key: "logos/abc.png" });
    await expect(presets.addLogo(new File([new Uint8Array([4, 5])], "본관 로고.png"))).resolves.toEqual({ key: "logos/abc.png" });
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("presets_add_logo", new Uint8Array([4, 5]), {
      headers: { "x-file-name": "%EB%B3%B8%EA%B4%80%20%EB%A1%9C%EA%B3%A0.png" },
    });
  });

  it("addLogo 10MB 는 보내고, 초과면 백엔드를 부르지 않고 E_FILE_SIZE(limit \"10\") 로 거부한다", async () => {
    invokeMock.mockResolvedValueOnce({ key: "logos/a.png" });
    await presets.addLogo(sizedFile("ok.png", 10 * MB));
    expect(invokeMock).toHaveBeenCalledOnce();
    invokeMock.mockClear();
    await expect(presets.addLogo(sizedFile("logo.svg", 10 * MB + 1))).rejects.toMatchObject({
      code: "E_FILE_SIZE",
      params: { file: "logo.svg", limit: "10" },
    });
    expect(invokeMock).not.toHaveBeenCalled();
    expect(infoMock).toHaveBeenCalledExactlyOnceWith("presets_add_logo E_FILE_SIZE");
    expect(logMock).not.toHaveBeenCalled();
  });

  it("addLogo 명령이 없으면 AppError(E_IPC) 로 던진다", async () => {
    invokeMock.mockRejectedValueOnce("command presets_add_logo not found");
    await expect(presets.addLogo(new File([], "a.png"))).rejects.toMatchObject({ code: "E_IPC", params: { cmd: "presets_add_logo" } });
    expect(logMock).toHaveBeenCalledExactlyOnceWith("presets_add_logo E_IPC");
  });
});

describe("settings", () => {
  const KEY = "sk-MARKER-7f3c9e1d-9f3a";

  it.each([
    ["get", () => settings.get(), "settings_get", undefined],
    ["recheck", () => settings.recheck(), "settings_recheck", undefined],
    ["setOrder", () => settings.setOrder(["codex", "claude", "agy"]), "settings_set_order", { order: ["codex", "claude", "agy"] }],
    ["setAuth", () => settings.setAuth("claude", "apiKey"), "settings_set_auth", { id: "claude", mode: "apiKey" }],
    ["saveKey", () => settings.saveKey("claude", KEY), "settings_save_key", { id: "claude", key: KEY }],
    ["removeKey", () => settings.removeKey("claude"), "settings_delete_key", { id: "claude" }],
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

describe("jobs", () => {
  const request: jobs.GenerateRequest = { presetId: "p1", prompt: "봄 세일", attachments: [], templateId: null, count: 2, provider: "auto" };
  const started: JobEvent = { type: "started", jobId: "00ab", provider: { id: "claude", name: "Claude" }, stepped: false };
  const sentChannel = () => (invokeMock.mock.calls[0][1] as { onEvent: { onmessage: (e: JobEvent) => void } }).onEvent;

  it("generate 는 jobs_generate 에 request 와 Channel(onEvent) 을 넘기고 작업 ID 를 돌려준다", async () => {
    invokeMock.mockResolvedValueOnce("00ab");
    const handle = await jobs.generate(request, () => {});
    expect(handle.jobId).toBe("00ab");
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("jobs_generate", { request, onEvent: expect.anything() }, undefined);
  });

  it("Channel 메시지는 onEvent 로 오고, unsubscribe 뒤로는 오지 않는다", async () => {
    invokeMock.mockResolvedValueOnce("00ab");
    const onEvent = vi.fn();
    const handle = await jobs.generate(request, onEvent);
    sentChannel().onmessage(started);
    expect(onEvent).toHaveBeenCalledExactlyOnceWith(started);
    handle.unsubscribe();
    sentChannel().onmessage({ type: "cancelled" });
    expect(onEvent).toHaveBeenCalledOnce();
  });

  it("generate 경계 거부(E_TOO_MANY) 를 AppError 로 던지고 다시 로그하지 않는다", async () => {
    invokeMock.mockRejectedValueOnce({ code: "E_TOO_MANY", message: "문구", params: { field: "attachments", n: "10" } });
    await expect(jobs.generate(request, () => {})).rejects.toMatchObject({ code: "E_TOO_MANY" });
    expect(logMock).not.toHaveBeenCalled();
  });

  it("cancel 은 jobs_cancel 에 jobId 를 넘긴다", async () => {
    invokeMock.mockResolvedValueOnce(null);
    await expect(jobs.cancel("00ab")).resolves.toBeNull();
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("jobs_cancel", { jobId: "00ab" }, undefined);
  });
});

describe("assets", () => {
  it("import 는 바이트 본문과 인코딩된 파일 이름(한글·공백) 헤더를 넘기고 결과를 돌려준다", async () => {
    const result = { key: null, name: "참고 자료.pdf", mime: "application/pdf", w: 0, h: 0 };
    invokeMock.mockResolvedValueOnce(result);
    await expect(assets.import(new File([new Uint8Array([7, 8])], "참고 자료.pdf"))).resolves.toEqual(result);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("assets_import", new Uint8Array([7, 8]), {
      headers: { "x-file-name": "%EC%B0%B8%EA%B3%A0%20%EC%9E%90%EB%A3%8C.pdf" },
    });
  });

  it.each([
    ["사진.png", 20],
    ["로고.SVG", 20],
    ["문서.pdf", 50],
    ["원본.ai", 50],
  ])("%s 는 %iMB 까지 보내고, 초과면 백엔드를 부르지 않고 E_FILE_SIZE 로 거부한다", async (name, mb) => {
    invokeMock.mockResolvedValueOnce({ key: null, name, mime: "x", w: 0, h: 0 });
    await assets.import(sizedFile(name, mb * MB));
    expect(invokeMock).toHaveBeenCalledOnce();
    invokeMock.mockClear();
    const err = await assets.import(sizedFile(name, mb * MB + 1)).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(AppError);
    expect(err).toMatchObject({ code: "E_FILE_SIZE", params: { file: name, limit: String(mb) } });
    expect(invokeMock).not.toHaveBeenCalled();
    expect(infoMock).toHaveBeenCalledExactlyOnceWith("assets_import E_FILE_SIZE");
    expect(JSON.stringify(infoMock.mock.calls)).not.toContain(name);
  });

  it("clearTmp 는 assets_clear_tmp 를 인자 없이 부른다", async () => {
    invokeMock.mockResolvedValueOnce(null);
    await expect(assets.clearTmp()).resolves.toBeNull();
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("assets_clear_tmp", undefined, undefined);
  });
});

describe("templates·projects·fonts.layout", () => {
  const ID = "0123456789abcdef";
  const PROMPT = "봄 세일 MARKER";
  const design = { canvas: { w: 1080, h: 1920 }, elements: [] } as unknown as Design;
  const preset = { v: 1, id: "p1", name: "본관 1F 세로", w: 1080, h: 1920 } as unknown as Preset;
  const attachment = { key: `${"ab".repeat(32)}.png`, name: "사진.png", mime: "image/png", w: 10, h: 20 };
  const request: projects.CreateRequest = { preset, design, attachments: [attachment], templateId: null, provider: "claude", prompt: PROMPT };
  const text: fonts.TextInput = { content: PROMPT, family: "Pretendard", weight: 700, size: 48, lineHeight: 1.2, width: 400, align: "center" };
  const calls: [string, () => Promise<unknown>, string, unknown][] = [
    ["templates.list", () => templates.list(), "templates_list", undefined],
    ["templates.save", () => templates.save(PROMPT, design), "templates_save", { name: PROMPT, design }],
    ["templates.remove", () => templates.remove(ID), "templates_delete", { id: ID }],
    ["projects.create", () => projects.create(request), "projects_create", { request }],
    ["projects.saveDesign", () => projects.saveDesign(ID, design), "projects_save_design", { id: ID, design }],
    ["projects.rename", () => projects.rename(ID, PROMPT), "projects_rename", { id: ID, name: PROMPT }],
    ["projects.reapply", () => projects.reapply(ID, preset), "projects_reapply", { id: ID, preset }],
    ["projects.list", () => projects.list(), "projects_list", undefined],
    ["projects.remove", () => projects.remove(ID), "projects_delete", { id: ID }],
    ["fonts.layout", () => fonts.layout([text]), "fonts_layout", { texts: [text] }],
  ];

  it.each(calls)("%s 는 %s 명령에 인자를 그대로 넘기고 결과를 돌려준다", async (_name, fn, cmd, args) => {
    const result = { marker: cmd };
    invokeMock.mockResolvedValueOnce(result);
    await expect(fn()).resolves.toBe(result);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith(cmd, args, undefined);
    expect(logMock).not.toHaveBeenCalled();
  });

  it.each(calls.filter(([name]) => ["projects.saveDesign", "projects.rename", "projects.reapply"].includes(name)))(
    "%s 는 없는 id 의 null 을 그대로 돌려준다",
    async (_name, fn) => {
      invokeMock.mockResolvedValueOnce(null);
      await expect(fn()).resolves.toBeNull();
    },
  );

  it.each([
    ["templates.remove", () => templates.remove("builtin-sale-portrait"), "E_READONLY"],
    ["projects.rename", () => projects.rename(ID, " "), "E_REQUIRED"],
    ["fonts.layout", () => fonts.layout([text]), "E_TOO_MANY"],
  ])("%s 백엔드 거부 %s 를 AppError 로 전달하고 다시 로그하지 않는다", async (_name, fn, code) => {
    invokeMock.mockRejectedValueOnce({ code, message: "문구", params: { field: "x" } });
    const err = await fn().catch((e: unknown) => e);
    expect(err).toBeInstanceOf(AppError);
    expect(err).toMatchObject({ code, params: { field: "x" } });
    expect(logMock).not.toHaveBeenCalled();
  });

  it.each(calls)("%s 명령이 없으면 E_IPC 로 던지고 명령·코드만 ERROR 한 줄(인자 없음)", async (_name, fn, cmd) => {
    invokeMock.mockRejectedValueOnce(`command ${cmd} not found`);
    await expect(fn()).rejects.toMatchObject({ code: "E_IPC", params: { cmd } });
    expect(logMock.mock.calls).toEqual([[`${cmd} E_IPC`]]);
    expect(JSON.stringify(logMock.mock.calls)).not.toContain("MARKER");
  });
});
