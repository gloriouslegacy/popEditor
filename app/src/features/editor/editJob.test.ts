import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { limits, type Design, type DesignChange, type Element, type Preset, type ProjectMeta } from "../../domain";
import { AppError, jobs, projects, type ProviderRef } from "../../ipc";
import { refreshUsageOf } from "../settings";
import { clip, summarize } from "./summary";
import { useEditJob, type EditJobOptions } from "./useEditJob";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  jobs: { edit: vi.fn(), cancel: vi.fn() },
  projects: { recordEdit: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));
vi.mock("../settings", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../settings")>()),
  refreshUsageOf: vi.fn(),
}));

const box = { x: 10, y: 20, w: 100, h: 50, rotation: 0 };
const title: Element = {
  id: "aaaaaaaa", role: "title", ...box, kind: "text", text: "봄 세일", font: { family: "Pretendard", weight: 700 },
  size: 72, color: "#112233", align: "left", lineHeight: 1.2,
};
const price: Element = { ...title, id: "bbbbbbbb", role: "price", text: "9,900원", size: 48 };
const shape: Element = { id: "cccccccc", ...box, kind: "shape", fill: "#FF0000", stroke: null, geom: "rect", radius: 0 };
const image: Element = { id: "dddddddd", ...box, kind: "image", src: null, fit: "cover" };
const DESIGN: Design = { v: 1, canvas: { w: 1080, h: 1080, background: "#FFFFFF" }, elements: [title, price, shape, image] };
const AFTER: Design = { ...DESIGN, elements: [{ ...title, size: 96 }, { ...price, color: "#E60012" }, shape, image] };
const EDITED: Design = { ...DESIGN, elements: [{ ...title, text: "여름 세일" }, price, shape, image] };
const CHANGES: DesignChange[] = [
  { id: title.id, role: "title", kind: "size", from: 72, to: 96 },
  { id: price.id, role: "price", kind: "color", from: "#112233", to: "#E60012" },
];
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const unsubscribe = vi.fn();
const editMock = vi.mocked(jobs.edit);
const recordMock = vi.mocked(projects.recordEdit);
const onApply = vi.fn<EditJobOptions["onApply"]>();
const onRecorded = vi.fn();
const PROPS: EditJobOptions = { projectId: "p1", preset: {} as Preset, design: DESIGN, rev: 3, selected: title.id, onApply, onRecorded };

beforeEach(() => {
  vi.clearAllMocks();
  editMock.mockResolvedValue({ jobId: "j1", unsubscribe });
  vi.mocked(jobs.cancel).mockResolvedValue(null);
  recordMock.mockResolvedValue({ id: "p1" } as ProjectMeta);
  onApply.mockResolvedValue();
});
afterEach(() => vi.useRealTimers());

const flush = () => act(async () => {});
const emit = (ev: jobs.EditEvent) => act(() => editMock.mock.lastCall![1](ev));
const started = () => emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
const edited = (design: Design, changes: DesignChange[], skipped = 0) => emit({ type: "edited", provider: CLAUDE, design, changes, skipped });

/** 문장을 넣고 보낸 뒤 started 까지. */
async function sent(props: EditJobOptions = PROPS, message = "제목 더 크게, 가격은 빨간색") {
  const view = renderHook((p: EditJobOptions) => useEditJob(p), { initialProps: props });
  act(() => view.result.current.setText(message));
  act(() => view.result.current.send(message, "claude"));
  await flush();
  await started();
  return view;
}

describe("useEditJob (F7)", () => {
  it("T7.1 정상 → 요청에 지금 시안·선택, onApply 로 recordEdit ok 1회(before·after·summary), 문장 비움", async () => {
    const { result } = await sent();
    expect(editMock.mock.lastCall![0]).toEqual({
      projectId: "p1", preset: PROPS.preset, design: DESIGN, message: "제목 더 크게, 가격은 빨간색", selected: title.id, provider: "claude",
    });
    expect(result.current.busy).toBe(true);
    await edited(AFTER, CHANGES);
    await flush();
    expect(onApply).toHaveBeenCalledTimes(1);
    expect(onApply).toHaveBeenCalledWith(AFTER, {
      user: "제목 더 크게, 가격은 빨간색", provider: CLAUDE, result: "ok", before: DESIGN, after: AFTER, summary: "제목 72→96px, 가격 색 #E60012",
    });
    expect(recordMock).not.toHaveBeenCalled();
    expect(unsubscribe).toHaveBeenCalled();
    expect(result.current.state).toEqual({ phase: "idle", partial: false });
    expect(result.current.text).toBe("");
  });

  it("적용 실패(onApply reject) → 실패 상태·문장 유지", async () => {
    onApply.mockRejectedValue(new AppError("E_SAVE", "projects_record_edit E_SAVE", { path: "design.json" }));
    const { result } = await sent();
    await edited(AFTER, CHANGES);
    await flush();
    expect(result.current.fail?.error.code).toBe("E_SAVE");
    expect(result.current.text).toBe("제목 더 크게, 가격은 빨간색");
  });

  it("T7.3 실패 → 시안 불변·recordEdit failed(code·message)·문장 유지", async () => {
    const { result } = await sent();
    const error = { code: "E_TIMEOUT", message: "x", params: { provider: "Claude", sec: "180" } };
    await emit({ type: "failed", error, retryOther: null });
    await flush();
    expect(onApply).not.toHaveBeenCalled();
    expect(recordMock).toHaveBeenCalledTimes(1);
    expect(recordMock).toHaveBeenCalledWith("p1", {
      user: "제목 더 크게, 가격은 빨간색", provider: CLAUDE, result: "failed", code: "E_TIMEOUT", message: expect.stringContaining("180"),
    });
    expect(onRecorded).toHaveBeenCalledTimes(1);
    expect(result.current.fail).toMatchObject({ phase: "failed", error, provider: CLAUDE });
    expect(result.current.text).toBe("제목 더 크게, 가격은 빨간색");
  });

  it("실행 전 거부(started 없는 failed·요청 reject)는 기록하지 않는다", async () => {
    const { result } = renderHook(() => useEditJob(PROPS));
    act(() => result.current.send("a", "claude"));
    await flush();
    await emit({ type: "failed", error: { code: "E_PROVIDER_UNUSABLE", message: "x", params: {} }, retryOther: null });
    editMock.mockRejectedValueOnce(new AppError("E_TOO_MANY", "jobs_edit E_TOO_MANY"));
    act(() => result.current.send("a", "claude"));
    await flush();
    expect(result.current.fail?.error.code).toBe("E_TOO_MANY");
    expect(recordMock).not.toHaveBeenCalled();
  });

  it("T7.6 취소 버튼 → jobs.cancel·시안 불변·recordEdit failed E_CANCELLED·문장 유지", async () => {
    const { result } = await sent();
    act(() => result.current.cancel());
    expect(jobs.cancel).toHaveBeenCalledWith("j1");
    expect(result.current.state).toMatchObject({ phase: "running", cancelling: true });
    await emit({ type: "cancelled" });
    expect(recordMock).toHaveBeenCalledWith("p1", { user: "제목 더 크게, 가격은 빨간색", provider: CLAUDE, result: "failed", code: "E_CANCELLED", message: "취소했습니다" });
    expect(onApply).not.toHaveBeenCalled();
    expect(result.current.state).toEqual({ phase: "idle", partial: false });
    expect(result.current.text).toBe("제목 더 크게, 가격은 빨간색");
  });

  it("F13 edited 면 그 연결 사용량을 1회 다시 묻고, 실패·취소면 묻지 않는다", async () => {
    await sent();
    await edited(AFTER, CHANGES);
    expect(refreshUsageOf).toHaveBeenCalledExactlyOnceWith("claude");
    vi.mocked(refreshUsageOf).mockClear();
    await sent();
    await emit({ type: "failed", error: { code: "E_TIMEOUT", message: "x", params: {} }, retryOther: null });
    await sent();
    await emit({ type: "cancelled" });
    expect(refreshUsageOf).not.toHaveBeenCalled();
  });

  it("T7.12 이탈 → 기다리지 않고 jobs.cancel·recordEdit failed E_CANCELLED, 늦은 결과는 버림", async () => {
    const { unmount } = await sent();
    unmount();
    expect(unsubscribe).toHaveBeenCalled();
    expect(jobs.cancel).toHaveBeenCalledWith("j1");
    expect(recordMock).toHaveBeenCalledWith("p1", expect.objectContaining({ result: "failed", code: "E_CANCELLED" }));
    await edited(AFTER, CHANGES);
    expect(onApply).not.toHaveBeenCalled();
    expect(recordMock).toHaveBeenCalledTimes(1);
  });

  it("T7.5 rev 바뀜 → 확인 필요, 아니오 → 결과 버림·recordEdit notApplied·문장 유지", async () => {
    const { result, rerender } = await sent();
    rerender({ ...PROPS, design: EDITED, rev: 4 });
    await edited(AFTER, CHANGES);
    expect(result.current.state).toMatchObject({ phase: "confirm", result: { after: AFTER, changes: CHANGES } });
    expect(result.current.busy).toBe(true);
    act(() => result.current.confirm(false));
    expect(onApply).not.toHaveBeenCalled();
    expect(recordMock).toHaveBeenCalledWith("p1", { user: "제목 더 크게, 가격은 빨간색", provider: CLAUDE, result: "notApplied" });
    expect(result.current.state).toEqual({ phase: "idle", partial: false });
    expect(result.current.text).toBe("제목 더 크게, 가격은 빨간색");
  });

  it("확인 필요 중 이탈 → 기다리지 않고 recordEdit notApplied 1회(취소·중복 없음)", async () => {
    const { result, rerender, unmount } = await sent();
    rerender({ ...PROPS, design: EDITED, rev: 4 });
    await edited(AFTER, CHANGES);
    expect(result.current.state.phase).toBe("confirm");
    unmount();
    await flush();
    expect(recordMock).toHaveBeenCalledTimes(1);
    expect(recordMock).toHaveBeenCalledWith("p1", { user: "제목 더 크게, 가격은 빨간색", provider: CLAUDE, result: "notApplied" });
    expect(jobs.cancel).not.toHaveBeenCalled();
    expect(onApply).not.toHaveBeenCalled();
  });

  it("아니오 뒤 이탈 → notApplied 는 한 번만", async () => {
    const { result, rerender, unmount } = await sent();
    rerender({ ...PROPS, design: EDITED, rev: 4 });
    await edited(AFTER, CHANGES);
    act(() => result.current.confirm(false));
    unmount();
    expect(recordMock).toHaveBeenCalledTimes(1);
  });

  it("작업 ID 응답보다 이탈이 먼저 → 늦은 started 의 제공자로 cancel·E_CANCELLED 기록", async () => {
    let resolve!: (h: jobs.JobHandle) => void;
    editMock.mockReturnValueOnce(new Promise((r) => (resolve = r)));
    const { result, unmount } = renderHook(() => useEditJob(PROPS));
    act(() => result.current.send("a", "claude"));
    unmount();
    await started();
    expect(jobs.cancel).not.toHaveBeenCalled();
    resolve({ jobId: "j1", unsubscribe });
    await flush();
    expect(unsubscribe).toHaveBeenCalled();
    expect(jobs.cancel).toHaveBeenCalledWith("j1");
    expect(recordMock).toHaveBeenCalledTimes(1);
    expect(recordMock).toHaveBeenCalledWith("p1", { user: "a", provider: CLAUDE, result: "failed", code: "E_CANCELLED", message: "취소했습니다" });
  });

  it("T7.5 덮어쓰기 예 → before = 직접 편집 포함 지금 시안(M1)", async () => {
    const { result, rerender, unmount } = await sent();
    rerender({ ...PROPS, design: EDITED, rev: 4 });
    await edited(AFTER, CHANGES);
    act(() => result.current.confirm(true));
    await flush();
    expect(onApply).toHaveBeenCalledWith(AFTER, expect.objectContaining({ result: "ok", before: EDITED, after: AFTER }));
    expect(result.current.text).toBe("");
    unmount();
    expect(recordMock).not.toHaveBeenCalled();
  });

  it("변경 0 → 적용·확인 없이 recordEdit ok(before = after = 지금 시안, 변경 없음)", async () => {
    const { result, rerender } = await sent();
    rerender({ ...PROPS, design: EDITED, rev: 4 });
    await edited(DESIGN, []);
    expect(onApply).not.toHaveBeenCalled();
    expect(recordMock).toHaveBeenCalledWith("p1", {
      user: "제목 더 크게, 가격은 빨간색", provider: CLAUDE, result: "ok", before: EDITED, after: EDITED, summary: "변경 없음",
    });
    expect(result.current.state).toEqual({ phase: "idle", partial: false });
    expect(result.current.text).toBe("");
  });

  it("T7.4 skipped > 0 → 부분 적용 안내 상태", async () => {
    const { result } = await sent();
    await edited(AFTER, CHANGES, 2);
    await flush();
    expect(result.current.state).toEqual({ phase: "idle", partial: true });
  });

  it("경과 초 = 보낸 시각 기준, 1초마다", async () => {
    vi.useFakeTimers();
    const { result } = await sent();
    expect(result.current.elapsed).toBe(0);
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(result.current.elapsed).toBe(1);
    await act(() => vi.advanceTimersByTimeAsync(2000));
    expect(result.current.elapsed).toBe(3);
  });

  it("실패 버튼: 다른 제공자 재시도는 지금 시안으로 다시 보낸다", async () => {
    const { result, rerender } = await sent();
    const other = { id: "codex", name: "Codex" };
    await emit({ type: "failed", error: { code: "E_KEY", message: "x", params: {} }, retryOther: other });
    rerender({ ...PROPS, design: EDITED, rev: 4 });
    act(() => result.current.retry("other"));
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "codex", design: EDITED, message: "제목 더 크게, 가격은 빨간색" });
  });
});

describe("summary (T7.10)", () => {
  const sizes = (n: number): DesignChange[] => Array.from({ length: n }, (_, i) => ({ id: title.id, role: "title", kind: "size", from: i, to: i + 1 }));

  it("변경 0개 → 변경 없음", () => {
    expect(summarize([], DESIGN, DESIGN)).toBe("변경 없음");
  });

  it("5개까지는 모두, 넘으면 5개 + 외 <n>건", () => {
    expect(summarize(sizes(5), DESIGN, AFTER).split(", ")).toHaveLength(5);
    expect(summarize(sizes(7), DESIGN, AFTER)).toBe("제목 0→1px, 제목 1→2px, 제목 2→3px, 제목 3→4px, 제목 4→5px 외 2건");
    expect(summarize(sizes(1005), DESIGN, AFTER)).toMatch(/ 외 1,000건$/);
  });

  it("역할 없는 요소는 시안에서 종류를 찾아 이름(지운 것은 앞 시안에서)", () => {
    const after: Design = { ...DESIGN, elements: [title, price, shape] };
    const changes: DesignChange[] = [
      { id: shape.id, role: null, kind: "fill", from: "#FF0000", to: null },
      { id: image.id, role: null, kind: "remove" },
      { id: shape.id, role: null, kind: "resize", from: { w: 100, h: 50 }, to: { w: 200, h: 50 } },
    ];
    expect(summarize(changes, DESIGN, after)).toBe("도형 채우기 없음, 이미지 삭제, 도형 크기 100×50→200×50");
  });

  it("기록 문구는 chatReplyMaxChars 에서 자르고 끝을 …", () => {
    const max = limits.chatReplyMaxChars;
    expect(clip("가".repeat(max))).toBe("가".repeat(max));
    const cut = clip("가".repeat(max + 1));
    expect([...cut]).toHaveLength(max);
    expect(cut.endsWith("…")).toBe(true);
  });
});
