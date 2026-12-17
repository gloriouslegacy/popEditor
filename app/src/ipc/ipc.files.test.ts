import { describe, expect, it } from "vitest";
import { infoMock, invokeMock, logMock } from "./ipc.testkit";
import type { Preset } from "../domain";
import { AppError, assets, fonts, presets } from "./index";

const MB = 1024 * 1024;
/** 내용 없이 size 만 큰 File — 크기 사전 거름 검사용. */
const sizedFile = (name: string, size: number): File => {
  const file = new File([], name);
  Object.defineProperty(file, "size", { value: size });
  return file;
};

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

describe("fonts.listPc·copyPc (F20)", () => {
  it("fonts_list_pc 를 인자 없이 부르고 목록을 그대로 돌려준다", async () => {
    const rows = [{ id: "0123456789abcdef", family: "Malgun Gothic", weight: 400, hangul: true, variable: false }];
    invokeMock.mockResolvedValueOnce(rows);
    await expect(fonts.listPc()).resolves.toEqual(rows);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("fonts_list_pc", undefined, undefined);
  });

  it("fonts_copy_pc 에 목록 id 만 넘긴다", async () => {
    invokeMock.mockResolvedValueOnce({ family: "Malgun Gothic", weight: 400 });
    await expect(fonts.copyPc("0123456789abcdef")).resolves.toEqual({ family: "Malgun Gothic", weight: 400 });
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("fonts_copy_pc", { id: "0123456789abcdef" }, undefined);
  });
});

describe("presets", () => {
  const preset = { v: 1, id: "", name: "본관 1F 세로", w: 1080, h: 1920 } as unknown as Preset;

  it.each([
    ["list", () => presets.list(), "presets_list", undefined],
    ["get", () => presets.get("0123456789abcdef"), "presets_get", { id: "0123456789abcdef" }],
    ["save", () => presets.save(preset), "presets_save", { preset }],
    ["duplicate", () => presets.duplicate("0123456789abcdef", "en"), "presets_duplicate", { id: "0123456789abcdef", language: "en" }],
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

  it("paste 는 assets_paste 에 remaining·nextIndex·language 를 넘기고 결과를 그대로 돌려준다", async () => {
    const result = { added: [], errors: [], empty: true, nextIndex: 3 };
    invokeMock.mockResolvedValueOnce(result);
    await expect(assets.paste(7, 3, "en")).resolves.toEqual(result);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("assets_paste", { remaining: 7, nextIndex: 3, language: "en" }, undefined);
  });

  it("retainTmp 는 assets_retain_tmp 에 keep 을 넘기고 null 을 돌려준다", async () => {
    invokeMock.mockResolvedValueOnce(null);
    await expect(assets.retainTmp(["k1"])).resolves.toBeNull();
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("assets_retain_tmp", { keep: ["k1"] }, undefined);
  });
});
