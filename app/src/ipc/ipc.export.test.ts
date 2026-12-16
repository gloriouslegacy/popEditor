import { describe, expect, it } from "vitest";
import { invokeMock, logMock } from "./ipc.testkit";
import { AppError, exporter } from "./index";

describe("exporter", () => {
  const ID = "0123456789abcdef";
  const folder: exporter.ExportFolder = { path: "/home/u/Documents/popEditor", reverted: true };
  const prep: exporter.ExportPrep = {
    name: "MARKER",
    w: 1080,
    h: 1920,
    formats: ["png", "pdf"],
    dpi: 72,
    jpgQuality: 90,
    folder,
    warnings: [{ kind: "safeMargin", id: "e1" }],
  };
  const done: exporter.ExportDone = {
    files: [{ name: "MARKER_1080x1920.png", bytes: 1234 }],
    failures: [{ format: "pdf", error: { code: "E_SAVE", message: "export_run E_SAVE", params: {} } }],
    designWarnings: [{ kind: "safeMargin", id: "e1" }],
    warnings: [{ code: "W_FONT_FALLBACK", params: { font: "Noto Sans KR" } }, { code: "W_SVG_TEXT_FONT", params: {} }],
  };
  const image: exporter.PrintImage = { key: `${"a".repeat(64)}.png`, widthMm: 210, heightMm: 297 };
  const run = () => exporter.run(ID, ["png", "pdf"], 300, 90);
  const calls: [string, () => Promise<unknown>, string, unknown, unknown][] = [
    ["prepare", () => exporter.prepare(ID), "export_prepare", { projectId: ID }, prep],
    ["pickFolder", () => exporter.pickFolder(), "export_pick_folder", undefined, folder],
    ["openFolder", () => exporter.openFolder(), "export_open_folder", undefined, null],
    ["run", run, "export_run", { projectId: ID, formats: ["png", "pdf"], dpi: 300, jpgQuality: 90 }, done],
    ["printImage", () => exporter.printImage(ID), "export_print_image", { projectId: ID }, image],
  ];

  it.each(calls)("%s 는 %s 명령에 인자를 그대로 넘기고 결과를 돌려준다", async (_name, fn, cmd, args, result) => {
    invokeMock.mockResolvedValueOnce(result);
    await expect(fn()).resolves.toBe(result);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith(cmd, args, undefined);
    expect(logMock).not.toHaveBeenCalled();
  });

  it.each([calls[0], calls[1], calls[3], calls[4]])("%s 의 null(없는 id·취소)을 그대로 돌려준다", async (_name, fn) => {
    invokeMock.mockResolvedValueOnce(null);
    await expect(fn()).resolves.toBeNull();
  });

  it.each([
    ["prepare", () => exporter.prepare(ID), "E_FILE_BROKEN", { file: "x" }],
    ["pickFolder", () => exporter.pickFolder(), "E_FORMAT", { field: "L_FIELD_EXPORT_FOLDER", example: "/home" }],
    ["run", run, "E_RANGE", { field: "L_FIELD_DPI", min: "72", max: "600" }],
    ["printImage", () => exporter.printImage(ID), "E_SAVE", {}],
  ])("%s 백엔드 거부 %s 를 AppError 로 전달하고 다시 로그하지 않는다", async (_name, fn, code, params) => {
    invokeMock.mockRejectedValueOnce({ code, message: "x", params });
    const err = await fn().catch((e: unknown) => e);
    expect(err).toBeInstanceOf(AppError);
    expect(err).toMatchObject({ code, params });
    expect(logMock).not.toHaveBeenCalled();
  });

  it.each(calls)("%s 명령이 없으면 E_IPC 로 던지고 명령·코드만 ERROR 한 줄(인자 없음)", async (_name, fn, cmd) => {
    invokeMock.mockRejectedValueOnce(`command ${cmd} not found`);
    await expect(fn()).rejects.toMatchObject({ code: "E_IPC", params: { cmd } });
    expect(logMock.mock.calls).toEqual([[`${cmd} E_IPC`]]);
    expect(JSON.stringify(logMock.mock.calls)).not.toContain(ID);
  });
});
