import { describe, expect, it, vi } from "vitest";
import { invokeMock, logMock } from "./ipc.testkit";
import { jobs, type JobEvent } from "./index";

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
