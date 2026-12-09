import { describe, expect, it, vi } from "vitest";
import { invokeMock, logMock } from "./ipc.testkit";
import type { Design, Preset } from "../domain";
import { AppError, jobs, type JobEvent } from "./index";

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

  describe("edit", () => {
    const design = { canvas: { w: 1080, h: 1920 }, elements: [] } as unknown as Design;
    const preset = { v: 1, id: "p1", name: "본관 1F 세로", w: 1080, h: 1920 } as unknown as Preset;
    const editReq: jobs.EditRequest = { projectId: "0123456789abcdef", preset, design, message: "제목 키워줘", selected: "e1", provider: "claude" };
    const edited: jobs.EditEvent = { type: "edited", provider: { id: "claude", name: "Claude" }, design, changes: [], skipped: 1 };

    it("jobs_edit 에 request 와 Channel(onEvent) 을 넘기고 작업 ID 를 돌려준다", async () => {
      invokeMock.mockResolvedValueOnce("00cd");
      const handle = await jobs.edit(editReq, () => {});
      expect(handle.jobId).toBe("00cd");
      expect(invokeMock).toHaveBeenCalledExactlyOnceWith("jobs_edit", { request: editReq, onEvent: expect.anything() }, undefined);
    });

    it("edited 이벤트는 onEvent 로 그대로 오고, unsubscribe 뒤로는 오지 않는다", async () => {
      invokeMock.mockResolvedValueOnce("00cd");
      const onEvent = vi.fn();
      const handle = await jobs.edit(editReq, onEvent);
      sentChannel().onmessage(started);
      sentChannel().onmessage(edited as unknown as JobEvent);
      expect(onEvent.mock.calls).toEqual([[started], [edited]]);
      handle.unsubscribe();
      sentChannel().onmessage({ type: "cancelled" });
      expect(onEvent).toHaveBeenCalledTimes(2);
    });

    it("경계 거부(E_REQUIRED) 는 AppError 로 던지고 다시 로그하지 않는다", async () => {
      invokeMock.mockRejectedValueOnce({ code: "E_REQUIRED", message: "문구", params: { field: "message" } });
      const err = await jobs.edit(editReq, () => {}).catch((e: unknown) => e);
      expect(err).toBeInstanceOf(AppError);
      expect(err).toMatchObject({ code: "E_REQUIRED", params: { field: "message" } });
      expect(logMock).not.toHaveBeenCalled();
    });

    it("명령이 없으면 asAppError 경로로 E_IPC 와 명령·코드만 ERROR 한 줄", async () => {
      invokeMock.mockRejectedValueOnce("command jobs_edit not found");
      await expect(jobs.edit(editReq, () => {})).rejects.toMatchObject({ code: "E_IPC", params: { cmd: "jobs_edit" } });
      expect(logMock.mock.calls).toEqual([["jobs_edit E_IPC"]]);
    });
  });

  it("cancel 은 jobs_cancel 에 jobId 를 넘긴다", async () => {
    invokeMock.mockResolvedValueOnce(null);
    await expect(jobs.cancel("00ab")).resolves.toBeNull();
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("jobs_cancel", { jobId: "00ab" }, undefined);
  });
});
