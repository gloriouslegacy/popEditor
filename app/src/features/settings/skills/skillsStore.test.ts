// T15.4(화면 쪽): 목록 공유 상태 — 불러오기·새로고침·저장/삭제/켜기 뒤 갱신·사전 검사·되돌림·연속 클릭 가드.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { skills } from "../../../ipc";

const m = vi.hoisted(() => ({ list: vi.fn(), save: vi.fn(), remove: vi.fn(), setEnabled: vi.fn() }));
vi.mock("../../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../ipc")>()),
  skills: m,
}));

const row = (name: string, over: Partial<skills.SkillRow> = {}): skills.SkillRow => ({
  name,
  title: name,
  description: "",
  when: "manual",
  where: ["generate", "edit"],
  enabled: true,
  builtin: false,
  bodyBytes: 1,
  ...over,
});
const SALE = row("sale-copy", { builtin: true });
const MINE = row("brand-tone");
const input = (over: Partial<skills.SkillInput> = {}): skills.SkillInput => ({
  name: "new-one",
  title: "New",
  description: "",
  body: "x",
  when: "manual",
  where: ["generate"],
  overwrite: false,
  ...over,
});
/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. 백엔드 실패는 `call` 이 만든 AppError 꼴(fail). */
async function fresh(rows: skills.SkillRow[] = [SALE, MINE]) {
  vi.resetModules();
  const store = await import("./skillsStore");
  const { AppError } = await import("../../../ipc");
  m.list.mockResolvedValueOnce(rows);
  await store.load();
  return { ...store, fail: (code: string) => new AppError(code, `x ${code}`) };
}

function later<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

// 공용 setup 의 navigator 모의는 두고 ipc 모의만 비운다.
beforeEach(() => Object.values(m).forEach((f) => f.mockReset()));

describe("불러오기·새로고침", () => {
  it("load 는 한 번만 부른다", async () => {
    const s = await fresh();
    await s.load();
    expect(m.list).toHaveBeenCalledTimes(1);
    expect(s.getSkillsState().rows).toEqual([SALE, MINE]);
  });

  it("refresh 실패면 지난 목록을 두고 error, 성공하면 바꿈", async () => {
    const s = await fresh();
    m.list.mockRejectedValueOnce(s.fail("E_FILE_BROKEN"));
    expect(await s.refresh()).toBe(false);
    expect(s.getSkillsState()).toMatchObject({ rows: [SALE, MINE], error: { code: "E_FILE_BROKEN" } });
    m.list.mockResolvedValueOnce([SALE]);
    expect(await s.refresh()).toBe(true);
    expect(s.getSkillsState().rows).toEqual([SALE]);
  });
});

describe("save", () => {
  it("사전 검사에 걸리면 백엔드를 부르지 않고 같은 코드로 던진다(기본 이름은 목록에서)", async () => {
    const s = await fresh();
    await expect(s.save(input({ name: "sale-copy" }))).rejects.toMatchObject({ code: "E_DUP_NAME" });
    await expect(s.save(input({ title: "" }))).rejects.toMatchObject({ code: "E_RANGE", params: { field: "title" } });
    expect(m.save).not.toHaveBeenCalled();
  });

  it("saved 면 목록을 다시 읽는다", async () => {
    const s = await fresh();
    const saved = row("new-one");
    m.save.mockResolvedValueOnce({ status: "saved", row: saved });
    m.list.mockResolvedValueOnce([SALE, MINE, saved]);
    expect(await s.save(input())).toEqual({ status: "saved", row: saved });
    expect(m.save).toHaveBeenCalledWith(input());
    expect(s.getSkillsState()).toMatchObject({ rows: [SALE, MINE, saved], busy: false });
  });

  it("exists 면 목록을 그대로 두고 결과만", async () => {
    const s = await fresh();
    m.save.mockResolvedValueOnce({ status: "exists" });
    expect(await s.save(input({ name: "brand-tone" }))).toEqual({ status: "exists" });
    expect(m.list).toHaveBeenCalledTimes(1);
  });

  it("백엔드 실패는 AppError 로 던지고 목록·busy 를 되돌린다", async () => {
    const s = await fresh();
    m.save.mockRejectedValueOnce(s.fail("E_SAVE"));
    await expect(s.save(input())).rejects.toMatchObject({ name: "AppError", code: "E_SAVE" });
    expect(s.getSkillsState()).toMatchObject({ rows: [SALE, MINE], busy: false });
  });

  it("저장 중 다시 누르면 부르지 않고 null", async () => {
    const s = await fresh();
    const pending = later<skills.SaveOutcome>();
    m.save.mockReturnValueOnce(pending.promise);
    const first = s.save(input());
    expect(await s.save(input())).toBeNull();
    expect(m.save).toHaveBeenCalledTimes(1);
    pending.resolve({ status: "exists" });
    await first;
    expect(s.getSkillsState().busy).toBe(false);
  });
});

describe("remove", () => {
  it("성공하면 목록을 다시 읽는다", async () => {
    const s = await fresh();
    m.remove.mockResolvedValueOnce(null);
    m.list.mockResolvedValueOnce([SALE]);
    expect(await s.remove("brand-tone")).toBe(true);
    expect(m.remove).toHaveBeenCalledWith("brand-tone");
    expect(s.getSkillsState().rows).toEqual([SALE]);
  });

  it("실패하면 error 에 남기고 목록 그대로", async () => {
    const s = await fresh();
    m.remove.mockRejectedValueOnce(s.fail("E_READONLY"));
    expect(await s.remove("sale-copy")).toBe(false);
    expect(s.getSkillsState()).toMatchObject({ rows: [SALE, MINE], busy: false, error: { code: "E_READONLY" } });
    expect(m.list).toHaveBeenCalledTimes(1);
  });
});

describe("setEnabled", () => {
  it("먼저 바꿔 보이고 응답 줄로 바꾼다", async () => {
    const s = await fresh();
    const pending = later<skills.SkillRow | null>();
    m.setEnabled.mockReturnValueOnce(pending.promise);
    const done = s.setEnabled("brand-tone", false);
    expect(s.getSkillsState().rows?.[1].enabled).toBe(false);
    pending.resolve(row("brand-tone", { enabled: false, bodyBytes: 9 }));
    expect(await done).toBe(true);
    expect(s.getSkillsState().rows?.[1]).toMatchObject({ enabled: false, bodyBytes: 9 });
    expect(m.list).toHaveBeenCalledTimes(1);
  });

  it("실패하면 저장된 값으로 되돌리고 error", async () => {
    const s = await fresh();
    m.setEnabled.mockRejectedValueOnce(s.fail("E_SAVE"));
    expect(await s.setEnabled("sale-copy", false)).toBe(false);
    expect(s.getSkillsState()).toMatchObject({ rows: [SALE, MINE], error: { code: "E_SAVE" } });
  });

  it("없어진 스킬(null)이면 목록을 다시 읽는다", async () => {
    const s = await fresh();
    m.setEnabled.mockResolvedValueOnce(null);
    m.list.mockResolvedValueOnce([SALE]);
    expect(await s.setEnabled("brand-tone", false)).toBe(true);
    expect(s.getSkillsState().rows).toEqual([SALE]);
  });

  it("다른 요청 중이면 부르지 않는다", async () => {
    const s = await fresh();
    const pending = later<null>();
    m.remove.mockReturnValueOnce(pending.promise);
    m.list.mockResolvedValueOnce([SALE]);
    const removing = s.remove("brand-tone");
    expect(await s.setEnabled("sale-copy", false)).toBe(false);
    expect(m.setEnabled).not.toHaveBeenCalled();
    pending.resolve(null);
    await removing;
  });
});
