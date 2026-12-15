import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { AiOverview, settings } from "../../../ipc";

type Provider = settings.UsageProvider;
type Row = settings.UsageRow;
type Conn = settings.ConnRow;

const m = vi.hoisted(() => ({ get: vi.fn(), recheck: vi.fn(), setOrder: vi.fn(), unlockKeys: vi.fn(), usage: vi.fn(), setUsage: vi.fn() }));
vi.mock("../../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../ipc")>()),
  settings: m,
}));

const SEC = 1000;
const MIN = 60 * SEC;
const PREFS: settings.UsagePrefs = { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] };

const conn = (id: Conn["id"], over: Partial<Conn> = {}): Conn => ({
  id,
  group: "sub",
  transport: "cli",
  state: "connected",
  lamp: "green",
  auto: true,
  direct: true,
  keyLast4: null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, effort: null, models: [], efforts: [] },
  ...over,
});
const CLAUDE = conn("claude");
const CODEX = conn("codex");
const CODEX_OUT = conn("codex", { state: "loginNeeded", direct: false });
const CHATGPT = conn("chatgpt", { transport: "http" });
const key = (id: Conn["id"], over: Partial<Conn>) => conn(id, { group: "key", transport: "http", state: null, lamp: null, direct: false, ...over });
const OPENROUTER = key("openrouter", { group: "free", direct: true });

const overview = (conns: Conn[], usage: Partial<settings.UsagePrefs> = {}): AiOverview => ({
  rows: [],
  order: ["claude", "chatgpt", "codex", "agy"],
  usage: { ...PREFS, ...usage },
  badge: "none",
  defaultProvider: null,
  conns,
  modelsFailed: [],
});
const row = (provider: Provider, over: Partial<Row> = {}): Row => ({
  provider,
  windows: [{ kind: "weekly", usedPercent: 40, resetsAt: null, model: null, used: null, limit: null }],
  plan: null,
  fetchedAt: new Date().toISOString(),
  error: null,
  deferred: false,
  hidden: false,
  ...over,
});

/** 응답을 테스트가 정하는 시점에 준다. */
function later<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let focused = true;
let stop = () => {};
const advance = (ms: number) => vi.advanceTimersByTimeAsync(ms);
/** 지난 확인 뒤의 조회 목록. */
const asked = () => m.usage.mock.calls.splice(0).map(([provider, force]) => (force ? `${provider}!` : provider));
const comeBack = async () => {
  focused = true;
  window.dispatchEvent(new Event("focus"));
  await advance(0);
};

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. */
async function fresh() {
  vi.resetModules();
  const ai = await import("../aiStore");
  const store = await import("./usageStore");
  stop = store.stopUsage;
  return { ai, ...store };
}

/** 첫 AI 상태 확인과 첫 조회가 끝난 저장소. 첫 조회 기록은 지운다. */
async function started(conns: Conn[], usage: Partial<settings.UsagePrefs> = {}) {
  const s = await fresh();
  m.get.mockResolvedValueOnce(overview(conns, usage));
  s.startUsage();
  await s.ai.load();
  await advance(0);
  m.usage.mockClear();
  return s;
}

beforeEach(() => {
  vi.useFakeTimers({ now: Date.parse("2026-12-14T12:00:00Z") });
  Object.values(m).forEach((f) => f.mockReset());
  m.usage.mockImplementation((p: Provider) => Promise.resolve(row(p)));
  focused = true;
  vi.spyOn(document, "hasFocus").mockImplementation(() => focused);
});

afterEach(() => {
  stop();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("자동 조회 시점(T13.6)", () => {
  it("첫 AI 상태 확인이 끝난 뒤 보일 연결만 한 번씩 묻는다(force 없음)", async () => {
    const s = await fresh();
    const first = later<AiOverview>();
    m.get.mockReturnValueOnce(first.promise);
    s.startUsage();
    void s.ai.load();
    await advance(MIN);
    expect(asked()).toEqual([]);
    expect(s.getUsageState().prefs).toBeNull();
    focused = false;
    first.resolve(overview([CLAUDE, CHATGPT, CODEX_OUT, conn("agy"), OPENROUTER], { usageHidden: ["agy"] }));
    await advance(0);
    expect(asked()).toEqual(["claude", "openrouter"]);
    expect(s.getUsageState()).toMatchObject({ prefs: { usageHidden: ["agy"] }, providers: ["claude", "openrouter"], refreshing: false });
    expect(Object.keys(s.getUsageState().rows)).toEqual(["claude", "openrouter"]);
  });

  it("포커스가 있는 동안 15분마다, 없으면 쉬었다가 돌아올 때 바로 묻는다", async () => {
    await started([CLAUDE]);
    await advance(15 * MIN - 1);
    expect(asked()).toEqual([]);
    await advance(1);
    expect(asked()).toEqual(["claude"]);
    focused = false;
    await advance(60 * MIN);
    expect(asked()).toEqual([]);
    await comeBack();
    expect(asked()).toEqual(["claude"]);
    await advance(15 * MIN);
    expect(asked()).toEqual(["claude"]);
  });

  it("창이 다시 활성이 될 때 마지막 조회가 5분을 넘었을 때만 묻는다", async () => {
    await started([CLAUDE]);
    await advance(5 * MIN);
    await comeBack();
    expect(asked()).toEqual([]);
    await advance(1);
    await comeBack();
    expect(asked()).toEqual(["claude"]);
  });

  it("연결됨으로 바뀐 연결과 키가 생긴 OpenRouter 만 바로 묻는다", async () => {
    const s = await started([CLAUDE, CODEX_OUT, key("openrouter", { group: "free" })]);
    m.recheck.mockResolvedValueOnce(overview([CLAUDE, CODEX, OPENROUTER]));
    await s.ai.recheck();
    expect(asked()).toEqual(["codex", "openrouter"]);
  });

  it("키링이 잠긴 OpenRouter 도 보일 연결이다", async () => {
    const s = await started([key("openrouter", { group: "free", keyLocked: true })]);
    expect(s.getUsageState().providers).toEqual(["openrouter"]);
  });

  it("숨김 응답(API 키로 로그인한 Codex)은 상태줄·팝업에서 빠지고 자동 조회는 그대로라 로그인이 바뀌면 다시 보인다", async () => {
    m.usage.mockImplementation((p: Provider) => Promise.resolve(row(p, p === "codex" ? { hidden: true, windows: [] } : {})));
    const s = await started([CLAUDE, CODEX]);
    expect(s.getUsageState().providers).toEqual(["claude"]);
    m.usage.mockImplementation((p: Provider) => Promise.resolve(row(p)));
    await advance(15 * MIN);
    expect(asked()).toEqual(["claude", "codex"]);
    expect(s.getUsageState().providers).toEqual(["claude", "codex"]);
  });

  it("실패한 연결은 포커스가 있을 때만 30초마다 다시 묻고 아이콘은 돌리지 않는다", async () => {
    m.usage.mockImplementation((p: Provider) => Promise.resolve(row(p, { error: p === "claude" ? "failed" : null })));
    const s = await started([CLAUDE, CODEX]);
    await advance(30 * SEC - 1);
    expect(asked()).toEqual([]);
    const reply = later<Row>();
    m.usage.mockReturnValueOnce(reply.promise);
    await advance(1);
    expect(asked()).toEqual(["claude"]);
    expect(s.getUsageState().refreshing).toBe(false);
    reply.resolve(row("claude", { error: "failed" }));
    await advance(0);
    focused = false;
    await advance(2 * MIN);
    expect(asked()).toEqual([]);
    await comeBack();
    expect(asked()).toEqual(["claude"]);
  });

  it("미뤄진 연결은 포커스와 무관하게 10초마다 다시 묻고, 끝나면 15분 간격으로 돌아간다", async () => {
    m.usage.mockResolvedValue(row("claude", { deferred: true }));
    await started([CLAUDE]);
    focused = false;
    await advance(10 * SEC);
    expect(asked()).toEqual(["claude"]);
    m.usage.mockResolvedValue(row("claude"));
    await advance(10 * SEC);
    expect(asked()).toEqual(["claude"]);
    await advance(MIN);
    expect(asked()).toEqual([]);
  });

  it("두 번 시작하거나 멈췄다 다시 시작해도 타이머는 한 벌, 멈추면 0개다", async () => {
    const s = await started([CLAUDE]);
    s.startUsage();
    s.stopUsage();
    expect(vi.getTimerCount()).toBe(0);
    s.startUsage();
    s.startUsage();
    await advance(0);
    expect(asked()).toEqual(["claude"]);
    await advance(15 * MIN);
    expect(asked()).toEqual(["claude"]);
    s.stopUsage();
    expect(vi.getTimerCount()).toBe(0);
    await comeBack();
    expect(asked()).toEqual([]);
  });
});

describe("값과 새로고침", () => {
  it("직접 새로고침은 보일 연결 전부를 force 로 묻고, 먼저 온 값부터 보이며 다 끝나야 아이콘이 멈춘다", async () => {
    const s = await started([CLAUDE, OPENROUTER]);
    const slow = later<Row>();
    m.usage.mockReturnValueOnce(slow.promise);
    s.refreshUsage();
    s.refreshUsage();
    await advance(0);
    expect(asked()).toEqual(["claude!", "openrouter!"]);
    expect(s.getUsageState().refreshing).toBe(true);
    const fast = s.getUsageState().rows.openrouter;
    expect(fast?.fetchedAt).not.toBeNull();
    slow.resolve(row("claude", { plan: "max" }));
    await advance(0);
    expect(s.getUsageState().refreshing).toBe(false);
    expect(s.getUsageState().rows.claude?.plan).toBe("max");
    expect(s.getUsageState().rows.openrouter).toBe(fast);
  });

  it("미뤄진 응답이면 아이콘을 멈추고, 보관 값이 없으면 확인 중으로 둔다", async () => {
    const s = await started([CLAUDE]);
    const kept = row("claude", { deferred: true });
    m.usage.mockResolvedValueOnce(kept);
    s.refreshUsage();
    await advance(0);
    expect(s.getUsageState()).toMatchObject({ refreshing: false, rows: { claude: kept } });
    m.usage.mockResolvedValueOnce(row("claude", { deferred: true, windows: [], fetchedAt: null }));
    await advance(10 * SEC);
    expect(s.getUsageState().rows).toEqual({});
  });

  it("호출이 실패한 연결만 실패로 보이고 다른 연결은 계속한다", async () => {
    m.usage.mockImplementation((p: Provider) => (p === "claude" ? Promise.reject({ code: "E_IPC", message: "x" }) : Promise.resolve(row(p))));
    const s = await started([CLAUDE, CODEX]);
    const { rows, refreshing } = s.getUsageState();
    expect(rows.claude).toMatchObject({ windows: [], error: "failed" });
    expect(rows.codex?.error).toBeNull();
    expect(refreshing).toBe(false);
  });

  it("연결이 끊기면 값을 버리고, 다시 연결된 뒤 온 앞 요청의 늦은 응답은 쓰지 않는다", async () => {
    const s = await started([CLAUDE]);
    const old = later<Row>();
    const next = later<Row>();
    m.usage.mockReturnValueOnce(old.promise).mockReturnValueOnce(next.promise);
    s.refreshUsage();
    m.recheck.mockResolvedValueOnce(overview([CODEX_OUT])).mockResolvedValueOnce(overview([CLAUDE]));
    await s.ai.recheck();
    expect(s.getUsageState()).toMatchObject({ providers: [], rows: {}, refreshing: false });
    await s.ai.recheck();
    expect(asked()).toEqual(["claude!", "claude"]);
    old.resolve(row("claude", { plan: "old" }));
    await advance(0);
    expect(s.getUsageState().rows).toEqual({});
    next.resolve(row("claude", { plan: "new" }));
    await advance(0);
    expect(s.getUsageState().rows.claude?.plan).toBe("new");
  });

  it("현재 시각을 1분마다 바꿔 구독한 화면에 알린다", async () => {
    const s = await started([CLAUDE]);
    const { result } = renderHook(() => s.useUsage());
    const before = result.current.now;
    await act(() => advance(MIN));
    expect(result.current.now - before).toBe(MIN);
  });

  it("링크는 연결된 ChatGPT 와 키를 등록한(잠긴 것 포함) API 키 연결만", async () => {
    const keys = [key("anthropic", { keyLast4: "" }), key("openai", {}), key("google", { keyLocked: true })];
    const s = await started([CHATGPT, ...keys, OPENROUTER]);
    expect(s.getUsageState().links).toEqual(["usage", "usage:anthropic", "usage:google"]);
    m.recheck.mockResolvedValueOnce(overview([{ ...CHATGPT, state: "loginNeeded" }, key("anthropic", {})]));
    await s.ai.recheck();
    expect(s.getUsageState().links).toEqual([]);
  });
});

describe("setUsage", () => {
  const OFF = { ...PREFS, subUsage: false };

  it("조회를 켜면 먼저 보이고, 저장이 끝난 뒤에 묻는다", async () => {
    const s = await started([CLAUDE, OPENROUTER], { subUsage: false });
    const reply = later<settings.UsagePrefs>();
    m.setUsage.mockReturnValueOnce(reply.promise);
    const done = s.setUsage(PREFS);
    expect(s.getUsageState()).toMatchObject({ prefs: PREFS, saving: true, providers: ["claude", "openrouter"] });
    expect(await s.setUsage(OFF)).toBeNull();
    expect(m.setUsage).toHaveBeenCalledExactlyOnceWith(PREFS);
    expect(asked()).toEqual([]);
    reply.resolve(PREFS);
    expect(await done).toBeNull();
    expect(asked()).toEqual(["claude"]);
    expect(s.getUsageState().saving).toBe(false);
  });

  it("끄거나 숨기면 값을 버리고 더 묻지 않는다. 옛 설정을 다시 실은 낙관 갱신에도 되돌아가지 않는다", async () => {
    const s = await started([CLAUDE, CODEX, OPENROUTER]);
    const next = { ...OFF, usageHidden: ["openrouter" as const] };
    m.setUsage.mockResolvedValueOnce(next);
    await s.setUsage(next);
    expect(s.getUsageState()).toMatchObject({ prefs: next, providers: [], rows: {} });
    m.setOrder.mockRejectedValueOnce({ code: "E_SAVE", message: "x" });
    await s.ai.move("codex", -1);
    expect(s.getUsageState().prefs).toEqual(next);
    await advance(20 * MIN);
    expect(asked()).toEqual([]);
  });

  it("저장에 실패하면 저장 전 설정과 값으로 되돌리고 오류를 돌려준다", async () => {
    const s = await started([CLAUDE]);
    const { rows } = s.getUsageState();
    m.setUsage.mockRejectedValueOnce({ code: "E_SAVE", message: "settings_set_usage E_SAVE" });
    expect(await s.setUsage(OFF)).toMatchObject({ code: "E_SAVE" });
    expect(s.getUsageState()).toMatchObject({ prefs: PREFS, saving: false, providers: ["claude"], rows });
    expect(asked()).toEqual([]);
  });
});

describe("연결 상태가 바뀐 직후 그 연결만 1회", () => {
  const LOCKED = key("openrouter", { group: "free", keyLocked: true });

  it("구독 연결이 연결됨으로 바뀌면 1회, 이미 연결됨이면 0회", async () => {
    const s = await started([CLAUDE, CODEX_OUT]);
    m.recheck.mockResolvedValueOnce(overview([CLAUDE, CODEX])).mockResolvedValueOnce(overview([CLAUDE, CODEX]));
    await s.ai.recheck();
    await advance(0);
    expect(asked()).toEqual(["codex"]);
    await s.ai.recheck();
    await advance(0);
    expect(asked()).toEqual([]);
  });

  it("잠금 해제 응답에서 OpenRouter 키 잠김이 풀리면 1회, 잠기지 않았던 응답이면 0회", async () => {
    const s = await started([CLAUDE, LOCKED]);
    m.unlockKeys.mockResolvedValueOnce(overview([CLAUDE, OPENROUTER])).mockResolvedValueOnce(overview([CLAUDE, OPENROUTER]));
    await s.ai.unlockKeys();
    await advance(0);
    expect(asked()).toEqual(["openrouter"]);
    await s.ai.unlockKeys();
    await advance(0);
    expect(asked()).toEqual([]);
  });

  it("잠금이 풀려도 상태줄 표시를 끈 OpenRouter 는 묻지 않는다", async () => {
    const s = await started([LOCKED], { usageHidden: ["openrouter"] });
    m.unlockKeys.mockResolvedValueOnce(overview([OPENROUTER], { usageHidden: ["openrouter"] }));
    await s.ai.unlockKeys();
    await advance(0);
    expect(asked()).toEqual([]);
  });

  it.each([
    ["표시 끔", CODEX, ["codex" as const]],
    ["연결됨 아님", CODEX_OUT, []],
  ])("구독 사용량 조회를 켜면 대상 구독 연결만 각 1회, %s·이미 묻던 OpenRouter 는 0회", async (_, codex, usageHidden) => {
    const s = await started([CLAUDE, codex, conn("agy"), OPENROUTER], { subUsage: false, usageHidden });
    const on = { ...PREFS, usageHidden };
    m.setUsage.mockResolvedValueOnce(on);
    await s.setUsage(on);
    await advance(0);
    expect(asked()).toEqual(["claude", "agy"]);
    expect(s.getUsageState().providers).toEqual(["claude", "agy", "openrouter"]);
  });
});

describe("refreshUsageOf(생성·수정 성공 뒤 1회)", () => {
  const refresh = async (s: { refreshUsageOf: (id: string) => void }, ...ids: string[]) => {
    ids.forEach((id) => s.refreshUsageOf(id));
    await advance(0);
    return asked();
  };

  it("보일 연결이면 그 연결 하나만 force 없이 묻는다", async () => {
    const s = await started([CLAUDE, CODEX, OPENROUTER]);
    expect(await refresh(s, "codex")).toEqual(["codex"]);
    expect(await refresh(s, "openrouter")).toEqual(["openrouter"]);
  });

  it("상태줄 표시 끔·연결됨 아님·4개 id 밖·숨김 응답이면 묻지 않는다", async () => {
    m.usage.mockImplementation((p: Provider) => Promise.resolve(row(p, p === "codex" ? { hidden: true, windows: [] } : {})));
    const s = await started([CLAUDE, CODEX, conn("agy", { state: "loginNeeded", direct: false })], { usageHidden: ["claude"] });
    expect(await refresh(s, "claude", "agy", "anthropic", "chatgpt", "codex")).toEqual([]);
  });

  it("구독 사용량 조회를 끄면 구독 연결은 묻지 않고 OpenRouter 는 묻는다", async () => {
    const s = await started([CLAUDE, OPENROUTER], { subUsage: false });
    expect(await refresh(s, "claude", "openrouter")).toEqual(["openrouter"]);
  });

  it("자동 조회를 시작하기 전에는 묻지 않는다", async () => {
    expect(await refresh(await fresh(), "claude")).toEqual([]);
  });
});
