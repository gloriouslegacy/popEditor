import { describe, expect, it } from "vitest";
import { invokeMock, logMock } from "./ipc.testkit";
import type { Design, Preset } from "../domain";
import { AppError, fonts, projects, templates } from "./index";

describe("templates·projects·fonts.layout", () => {
  const ID = "0123456789abcdef";
  const PROMPT = "봄 세일 MARKER";
  const design = { canvas: { w: 1080, h: 1920 }, elements: [] } as unknown as Design;
  const preset = { v: 1, id: "p1", name: "본관 1F 세로", w: 1080, h: 1920 } as unknown as Preset;
  const attachment = { key: `${"ab".repeat(32)}.png`, name: "사진.png", mime: "image/png", w: 10, h: 20 };
  const request: projects.CreateRequest = { preset, design, attachments: [attachment], templateId: null, provider: "claude", prompt: PROMPT };
  const text: fonts.TextInput = { content: PROMPT, family: "Pretendard", weight: 700, size: 48, lineHeight: 1.2, width: 400, align: "center" };
  const provider = { id: "claude", name: "Claude" };
  const okRecord: projects.EditRecord = { result: "ok", user: PROMPT, provider, before: design, after: design, summary: "제목 크기 48→64" };
  const failedRecord: projects.EditRecord = { result: "failed", user: PROMPT, provider, code: "E_CANCELLED", message: "취소했습니다" };
  const skipRecord: projects.EditRecord = { result: "notApplied", user: PROMPT, provider };
  const calls: [string, () => Promise<unknown>, string, unknown][] = [
    ["templates.list", () => templates.list(), "templates_list", undefined],
    ["templates.save", () => templates.save(PROMPT, design, "en"), "templates_save", { name: PROMPT, design, language: "en" }],
    ["templates.remove", () => templates.remove(ID), "templates_delete", { id: ID }],
    ["projects.create", () => projects.create(request, "ko"), "projects_create", { request, language: "ko" }],
    ["projects.create(en)", () => projects.create(request, "en"), "projects_create", { request, language: "en" }],
    ["projects.saveDesign", () => projects.saveDesign(ID, design), "projects_save_design", { id: ID, design }],
    ["projects.rename", () => projects.rename(ID, PROMPT), "projects_rename", { id: ID, name: PROMPT }],
    ["projects.reapply", () => projects.reapply(ID, preset), "projects_reapply", { id: ID, preset }],
    ["projects.list", () => projects.list(), "projects_list", undefined],
    ["projects.remove", () => projects.remove(ID), "projects_delete", { id: ID }],
    ["projects.open", () => projects.open(ID), "projects_open", { id: ID }],
    ["projects.history", () => projects.history(ID), "projects_history", { id: ID }],
    ["projects.recordEdit(ok)", () => projects.recordEdit(ID, okRecord), "projects_record_edit", { id: ID, record: okRecord }],
    ["projects.recordEdit(failed)", () => projects.recordEdit(ID, failedRecord), "projects_record_edit", { id: ID, record: failedRecord }],
    ["projects.recordEdit(notApplied)", () => projects.recordEdit(ID, skipRecord), "projects_record_edit", { id: ID, record: skipRecord }],
    ["projects.undo", () => projects.undo(ID), "projects_undo", { id: ID }],
    ["fonts.layout", () => fonts.layout([text]), "fonts_layout", { texts: [text] }],
  ];

  it.each(calls)("%s 는 %s 명령에 인자를 그대로 넘기고 결과를 돌려준다", async (_name, fn, cmd, args) => {
    const result = { marker: cmd };
    invokeMock.mockResolvedValueOnce(result);
    await expect(fn()).resolves.toBe(result);
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith(cmd, args, undefined);
    expect(logMock).not.toHaveBeenCalled();
  });

  it("recordEdit 은 result 태그를 평평하게(중첩 없이) 보낸다", async () => {
    invokeMock.mockResolvedValueOnce(null);
    await projects.recordEdit(ID, failedRecord);
    expect(invokeMock.mock.calls[0][1]).toEqual({
      id: ID,
      record: { result: "failed", user: PROMPT, provider, code: "E_CANCELLED", message: "취소했습니다" },
    });
  });

  const nullable = ["saveDesign", "rename", "reapply", "open", "history", "recordEdit(ok)", "undo"].map((n) => `projects.${n}`);
  it.each(calls.filter(([name]) => nullable.includes(name)))(
    "%s 는 없는 id 의 null 을 그대로 돌려준다",
    async (_name, fn) => {
      invokeMock.mockResolvedValueOnce(null);
      await expect(fn()).resolves.toBeNull();
    },
  );

  it.each([
    ["templates.remove", () => templates.remove("builtin-sale-portrait"), "E_READONLY"],
    ["projects.rename", () => projects.rename(ID, " "), "E_REQUIRED"],
    ["projects.undo", () => projects.undo(ID), "E_FORMAT"],
    ["projects.recordEdit", () => projects.recordEdit(ID, okRecord), "E_SAVE"],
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
