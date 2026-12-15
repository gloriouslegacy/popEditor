import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { AiOverview, ProviderRowDto, settings } from "../../ipc";
import { makeOverview } from "../../ipc/overview.testkit";
import { validateKey } from "./keyInput";

// 같은 모의 함수를 resetModules 뒤에도 쓰도록 hoisted 로 만든다.
const m = vi.hoisted(() => ({
  get: vi.fn(),
  recheck: vi.fn(),
  setOrder: vi.fn(),
  setEnabled: vi.fn(),
  logout: vi.fn(),
  saveKey: vi.fn(),
  removeKey: vi.fn(),
  setModel: vi.fn(),
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
}));

const row = (id: string, over: Partial<ProviderRowDto> = {}): ProviderRowDto => ({
  id,
  displayName: id,
  installed: true,
  login: "loggedIn",
  plan: "paid",
  imageInput: true,
  keySupported: true,
  keyLast4: null,
  keyLocked: false,
  unusableReason: null,
  dot: "green",
  choice: { model: null, effort: null, models: [], efforts: [] },
  ...over,
});

const OVERVIEW = makeOverview({ rows: [row("claude"), row("codex", { keyLast4: "7f3a" }), row("agy")] });

const SECRET = "sk-secret-key-1234567890";

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. AppError 도 같은 모듈 그래프에서 꺼내야 instanceof 가 맞는다. */
async function fresh() {
  vi.resetModules();
  const store = await import("./aiStore");
  const { AppError } = await import("../../ipc");
  return { ...store, AppError };
}

/** overview 를 받아 둔 상태의 저장소. */
async function loaded() {
  const s = await fresh();
  m.get.mockResolvedValueOnce(OVERVIEW);
  await s.load();
  return s;
}

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

describe("validateKey", () => {
  it.each([
    ["빈 값", ""],
    ["513자", "a".repeat(513)],
    ["가운데 공백", "ab cd"],
    ["탭", "ab\tcd"],
    ["줄바꿈", "abcd\n"],
    ["전각 공백", "ab　cd"],
    ["줄 없는 공백(NBSP)", "ab cd"],
    ["제어 문자 NUL", "ab\u0000cd"],
    ["제어 문자 ESC", "ab\u001bcd"],
  ])("%s → E_FORMAT, params 에 키 원문 없음", (_, key) => {
    const err = validateKey(key);
    expect(err?.code).toBe("E_FORMAT");
    if (key) expect(Object.values(err!.params)).not.toContain(key);
  });

  it.each([
    ["1자", "a"],
    ["512자", "a".repeat(512)],
    ["코드 포인트 512개(UTF-16 1024)", "😀".repeat(512)],
  ])("%s → 통과", (_, key) => {
    expect(validateKey(key)).toBeNull();
  });

  it("코드 포인트 513개는 거부", () => {
    expect(validateKey("😀".repeat(513))?.code).toBe("E_FORMAT");
  });
});

describe("load", () => {
  it("두 번 불러도(StrictMode) settings.get 은 1회, 응답이 상태가 된다", async () => {
    const s = await fresh();
    m.get.mockResolvedValue(OVERVIEW);
    await Promise.all([s.load(), s.load()]);
    await s.load();
    expect(m.get).toHaveBeenCalledTimes(1);
    expect(s.getAiState()).toEqual({ overview: OVERVIEW, busy: false, error: null });
  });

  it("배지·설정 창(훅 둘)이 같은 값을 본다", async () => {
    const s = await fresh();
    const badge = renderHook(() => s.useAiOverview());
    const dialog = renderHook(() => s.useAiOverview());
    m.get.mockResolvedValueOnce(OVERVIEW);
    await act(() => s.load());
    expect(badge.result.current.overview).toBe(OVERVIEW);
    expect(dialog.result.current).toBe(badge.result.current);
  });
});

describe("move", () => {
  it("낙관 갱신으로 order 를 먼저 바꾸고 setOrder 응답으로 교체한다", async () => {
    const s = await loaded();
    const reply: AiOverview = { ...OVERVIEW, order: ["codex", "claude", "agy"], defaultProvider: "codex" };
    let resolve!: (v: AiOverview) => void;
    m.setOrder.mockReturnValueOnce(new Promise((r) => (resolve = r)));
    const p = s.move("codex", -1);
    expect(m.setOrder).toHaveBeenCalledWith(["codex", "claude", "agy"]);
    expect(s.getAiState().overview?.order).toEqual(["codex", "claude", "agy"]);
    expect(s.getAiState().busy).toBe(true);
    resolve(reply);
    await p;
    expect(s.getAiState()).toEqual({ overview: reply, busy: false, error: null });
  });

  it("E_SAVE 실패면 이전 order 로 원복하고 error 코드를 남긴다", async () => {
    const s = await loaded();
    m.setOrder.mockRejectedValueOnce(new s.AppError("E_SAVE", "settings_set_order E_SAVE", { path: "settings.json" }));
    await s.move("agy", -1);
    expect(s.getAiState().overview).toBe(OVERVIEW);
    expect(s.getAiState().error?.code).toBe("E_SAVE");
    expect(s.getAiState().busy).toBe(false);
  });

  it("끝에서 더 못 가면 호출하지 않는다", async () => {
    const s = await loaded();
    await s.move("claude", -1);
    await s.move("agy", 1);
    expect(m.setOrder).not.toHaveBeenCalled();
  });

  it("AppError 가 아닌 실패는 E_IPC 로 원복하고 앱 로그에 ERROR 한 줄 남긴다", async () => {
    const s = await loaded();
    const { log } = await import("../../ipc");
    const errSpy = vi.spyOn(log, "error").mockImplementation(() => {});
    m.setOrder.mockRejectedValueOnce(new TypeError("boom"));
    await s.move("codex", 1);
    expect(s.getAiState().overview).toBe(OVERVIEW);
    expect(s.getAiState().error?.code).toBe("E_IPC");
    expect(errSpy).toHaveBeenCalledExactlyOnceWith("settings E_IPC");
    errSpy.mockRestore();
  });
});

describe("setEnabled · logout", () => {
  it("쓰지 않음은 disabled 를 먼저 바꾸고 응답으로 교체한다(true)", async () => {
    const s = await loaded();
    const reply = makeOverview({ ...OVERVIEW, disabled: ["codex"], auto: "claude" });
    let resolve!: (v: AiOverview) => void;
    m.setEnabled.mockReturnValueOnce(new Promise((r) => (resolve = r)));
    const p = s.setEnabled("codex", false);
    expect(m.setEnabled).toHaveBeenCalledWith("codex", false);
    expect(s.getAiState().overview?.disabled).toEqual(["codex"]);
    resolve(reply);
    expect(await p).toBe(true);
    expect(s.getAiState()).toEqual({ overview: reply, busy: false, error: null });
  });

  it("다시 쓰기는 disabled 에서 빼고, 실패(E_SAVE)면 원복·false", async () => {
    const s = await fresh();
    const off = makeOverview({ ...OVERVIEW, disabled: ["agy"] });
    m.get.mockResolvedValueOnce(off);
    await s.load();
    let reject!: (e: unknown) => void;
    m.setEnabled.mockReturnValueOnce(new Promise((_, r) => (reject = r)));
    const p = s.setEnabled("agy", true);
    expect(s.getAiState().overview?.disabled).toEqual([]);
    reject(new s.AppError("E_SAVE", "settings_set_enabled E_SAVE", { path: "settings.json" }));
    expect(await p).toBe(false);
    expect(s.getAiState().overview).toBe(off);
    expect(s.getAiState().error?.code).toBe("E_SAVE");
  });

  it("로그아웃은 응답 개요로 교체한다(true)", async () => {
    const s = await loaded();
    const reply = makeOverview({ ...OVERVIEW, auto: "codex" });
    m.logout.mockResolvedValueOnce(reply);
    expect(await s.logout("claude")).toBe(true);
    expect(m.logout).toHaveBeenCalledExactlyOnceWith("claude");
    expect(s.getAiState()).toEqual({ overview: reply, busy: false, error: null });
  });

  it("로그아웃 실패(E_LOGIN)면 개요 그대로·error·false", async () => {
    const s = await loaded();
    m.logout.mockRejectedValueOnce(new s.AppError("E_LOGIN", "settings_logout E_LOGIN", { provider: "Codex" }));
    expect(await s.logout("codex")).toBe(false);
    expect(s.getAiState().overview).toBe(OVERVIEW);
    expect(s.getAiState().error?.code).toBe("E_LOGIN");
  });
});

describe("setModel", () => {
  const conn = (id: settings.ConnId): settings.ConnRow => ({
    id,
    group: "key",
    transport: "http",
    state: null,
    lamp: null,
    auto: false,
    direct: true,
    keyLast4: "7f3a",
    keyLocked: false,
    imageInput: true,
    choice: { model: null, effort: "low", models: ["m-1", "m-2"], efforts: ["low", "high"] },
  });
  const WITH_CONNS = makeOverview({ ...OVERVIEW, conns: [conn("anthropic"), conn("openai")] });

  async function withConns() {
    const s = await fresh();
    m.get.mockResolvedValueOnce(WITH_CONNS);
    await s.load();
    return s;
  }

  it("conns 의 그 연결 choice 만 먼저 바꾸고 응답으로 교체한다(true)", async () => {
    const s = await withConns();
    let resolve!: (v: AiOverview) => void;
    m.setModel.mockReturnValueOnce(new Promise((r) => (resolve = r)));
    const p = s.setModel("openai", "m-2", "high");
    expect(m.setModel).toHaveBeenCalledExactlyOnceWith("openai", "m-2", "high");
    const conns = s.getAiState().overview?.conns ?? [];
    expect(conns.map((c) => [c.id, c.choice.model, c.choice.effort])).toEqual([
      ["anthropic", null, "low"],
      ["openai", "m-2", "high"],
    ]);
    resolve(WITH_CONNS);
    expect(await p).toBe(true);
    expect(s.getAiState()).toEqual({ overview: WITH_CONNS, busy: false, error: null });
  });

  it("옛 rows 도 함께 바꾸고, 실패(E_FORMAT)면 원복·false", async () => {
    const s = await withConns();
    m.setModel.mockRejectedValueOnce(new s.AppError("E_FORMAT", "settings_set_model E_FORMAT", {}));
    const p = s.setModel("claude", "x", null);
    expect(s.getAiState().overview?.rows[0].choice.model).toBe("x");
    expect(await p).toBe(false);
    expect(s.getAiState().overview).toBe(WITH_CONNS);
    expect(s.getAiState().error?.code).toBe("E_FORMAT");
  });
});

describe("saveKey · removeKey", () => {
  it.each([
    ["공백", "abc def"],
    ["513자", "a".repeat(513)],
    ["빈 값", ""],
  ])("%s → false·ipc 호출 없음·E_FORMAT", async (_, key) => {
    const s = await loaded();
    expect(await s.saveKey("claude", key)).toBe(false);
    expect(m.saveKey).not.toHaveBeenCalled();
    expect(s.getAiState().error?.code).toBe("E_FORMAT");
  });

  it("busy 중이면 false·ipc 호출 없음", async () => {
    const s = await loaded();
    m.recheck.mockReturnValueOnce(new Promise(() => {}));
    void s.recheck();
    expect(s.getAiState().busy).toBe(true);
    expect(await s.saveKey("claude", SECRET)).toBe(false);
    expect(m.saveKey).not.toHaveBeenCalled();
  });

  it("512자는 통과하고 응답 overview 로 교체한다(true)", async () => {
    const s = await loaded();
    const key = "a".repeat(512);
    const reply = { ...OVERVIEW, rows: [row("claude", { keyLast4: "aaaa" }), ...OVERVIEW.rows.slice(1)] };
    m.saveKey.mockResolvedValueOnce(reply);
    expect(await s.saveKey("claude", key)).toBe(true);
    expect(m.saveKey).toHaveBeenCalledWith("claude", key);
    expect(s.getAiState()).toEqual({ overview: reply, busy: false, error: null });
    expect(JSON.stringify(s.getAiState())).not.toContain(key);
  });

  it("E_KEYSTORE 실패면 false, error 에 키 원문이 없고 overview 는 그대로다", async () => {
    const s = await loaded();
    m.saveKey.mockRejectedValueOnce(new s.AppError("E_KEYSTORE", "settings_save_key E_KEYSTORE"));
    expect(await s.saveKey("claude", SECRET)).toBe(false);
    const { error, overview } = s.getAiState();
    expect(error?.code).toBe("E_KEYSTORE");
    expect(overview).toBe(OVERVIEW);
    expect(`${error?.message} ${JSON.stringify(error?.params)}`).not.toContain(SECRET);
    expect(JSON.stringify(s.getAiState())).not.toContain(SECRET);
  });

  it("removeKey·recheck 은 응답 overview 로 교체한다", async () => {
    const s = await loaded();
    const afterRemove = { ...OVERVIEW, rows: [OVERVIEW.rows[0], row("codex"), OVERVIEW.rows[2]] };
    const afterRecheck = { ...afterRemove, badge: "none" as const, defaultProvider: null };
    m.removeKey.mockResolvedValueOnce(afterRemove);
    await s.removeKey("codex");
    expect(m.removeKey).toHaveBeenCalledWith("codex");
    expect(s.getAiState().overview).toBe(afterRemove);
    m.recheck.mockResolvedValueOnce(afterRecheck);
    await s.recheck();
    expect(s.getAiState().overview).toBe(afterRecheck);
  });
});
