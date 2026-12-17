import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { JobEvent } from "../../ipc";

const m = vi.hoisted(() => ({ retainTmp: vi.fn() }));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  assets: m,
}));

const CLAUDE = { id: "claude", name: "Claude" };
const k = (c: string) => `${c.repeat(64)}.png`;

const done = (...names: string[]) =>
  ({ type: "done", requested: 3, provider: CLAUDE, preset: { name: "p" }, designs: names.map((templateName) => ({ templateName })) }) as unknown as JobEvent;
const FAILED = { type: "failed", error: { code: "E_CLI_RUN", message: "", params: {} }, retryOther: null } as JobEvent;
const CANCELLED = { type: "cancelled" } as JobEvent;

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다(앱을 새로 켠 것과 같음). */
async function fresh() {
  vi.resetModules();
  return import("./resultStore");
}

beforeEach(() => {
  m.retainTmp.mockReset();
  m.retainTmp.mockResolvedValue(null);
});

describe("T19.4 목록 교체 규칙(저장소)", () => {
  it("앱을 새로 켜면 목록이 비어 있다", async () => {
    const s = await fresh();
    expect(s.getResultList()).toBeNull();
  });

  it("1안 이상 성공하면 목록을 바꾸고 시안·첨부 키를 담고 열었던 프로젝트는 비운다", async () => {
    const s = await fresh();
    expect(s.replace(done("A", "B"), [k("a")], [])).toBe(true);
    const list = s.getResultList();
    expect(list?.designs.map((d) => d.templateName)).toEqual(["A", "B"]);
    expect(list).toMatchObject({ requested: 3, provider: CLAUDE, preset: { name: "p" }, attachments: [k("a")], opened: [null, null] });
  });

  it.each([
    ["실패", FAILED],
    ["취소", CANCELLED],
    ["0안 done", done()],
  ])("%s 면 앞 목록을 그대로 두고 tmp 를 건드리지 않는다", async (_n, ev) => {
    const s = await fresh();
    s.replace(done("A"), [k("a")], []);
    const before = s.getResultList();
    m.retainTmp.mockClear();
    expect(s.replace(ev, [k("b")], [k("c")])).toBe(false);
    expect(s.getResultList()).toBe(before);
    expect(m.retainTmp).not.toHaveBeenCalled();
  });

  it("목록이 바뀌면 남길 키 = 새 목록 키 ∪ 입력칸 키(중복 없이)로 retainTmp 한 번", async () => {
    const s = await fresh();
    s.replace(done("A"), [k("a")], []);
    m.retainTmp.mockClear();
    s.replace(done("C"), [k("b"), k("c")], [k("c"), k("d")]);
    expect(s.getResultList()?.attachments).toEqual([k("b"), k("c")]);
    expect(m.retainTmp).toHaveBeenCalledExactlyOnceWith([k("b"), k("c"), k("d")]);
  });

  it("tmp 정리가 실패해도 새 목록은 그대로", async () => {
    const s = await fresh();
    const { AppError } = await import("../../ipc");
    m.retainTmp.mockRejectedValueOnce(new AppError("E_FORMAT", "assets_retain_tmp E_FORMAT", { field: "keep" }));
    expect(s.replace(done("A"), [k("a")], [])).toBe(true);
    await Promise.resolve();
    expect(s.getResultList()?.designs).toHaveLength(1);
  });

  it("화면을 떠났다 돌아와도(훅 다시 마운트) 같은 목록, 바뀌면 구독자가 새 값을 받는다", async () => {
    const s = await fresh();
    s.replace(done("A"), [], []);
    const first = renderHook(() => s.useResultList());
    const kept = first.result.current;
    first.unmount();
    const again = renderHook(() => s.useResultList());
    expect(again.result.current).toBe(kept);
    act(() => void s.replace(done("B", "C"), [], []));
    expect(again.result.current?.designs).toHaveLength(2);
  });
});
