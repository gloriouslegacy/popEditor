import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, type AiOverview, type settings } from "../../../ipc";
import { makeOverview } from "../../../ipc/overview.testkit";

type Provider = settings.UsageProvider;
type Conn = settings.ConnRow;

const m = vi.hoisted(() => ({ get: vi.fn(), usage: vi.fn(), openLink: vi.fn() }));
vi.mock("../../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../ipc")>()),
  settings: m,
}));

const conn = (id: Conn["id"], over: Partial<Conn> = {}): Conn => ({
  id,
  group: "sub",
  transport: "cli",
  state: "connected",
  lamp: "green",
  direct: true,
  keyLast4: null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, cliDefault: true, effort: null, models: [], efforts: [] },
  ...over,
});
const ANTHROPIC_KEY = conn("anthropic", { group: "key", transport: "http", state: null, lamp: null, direct: false, keyLast4: "1234" });
const CONNS = [conn("codex"), conn("claude"), conn("agy", { state: "loginNeeded" }), conn("openrouter", { group: "free", transport: "http", state: null })];

const overview = (conns: Conn[], usage: Partial<settings.UsagePrefs> = {}): AiOverview => {
  const base = makeOverview({ order: [], conns });
  return { ...base, usage: { ...base.usage, ...usage } };
};

const NO_COUNT = { resetsAt: null, model: null, used: null, limit: null } as const;
const WINDOWS: Record<Provider, settings.UsageWindow[]> = {
  claude: [{ kind: "fiveHour", usedPercent: 9, ...NO_COUNT }, { kind: "weekly", usedPercent: 92, ...NO_COUNT }],
  codex: [{ kind: "fiveHour", usedPercent: 31, ...NO_COUNT }, { kind: "weekly", usedPercent: 12, ...NO_COUNT }],
  agy: [],
  openrouter: [{ kind: "freeToday", usedPercent: 40, resetsAt: null, model: null, used: 20, limit: 50 }],
};

beforeEach(() => {
  m.get.mockReset();
  m.openLink.mockReset().mockResolvedValue(undefined);
  m.usage.mockReset().mockImplementation(async (provider: Provider): Promise<settings.UsageRow> => ({
    provider,
    windows: WINDOWS[provider],
    plan: null,
    fetchedAt: new Date().toISOString(),
    error: null,
    deferred: false,
    hidden: false,
  }));
  // jsdom 에 ResizeObserver 가 없다(알림 없음 → 칩을 접지 않음).
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  return () => vi.unstubAllGlobals();
});

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. */
async function show(reply: Promise<AiOverview>, onOpenSettings?: () => void) {
  vi.resetModules();
  m.get.mockReturnValueOnce(reply);
  const ai = await import("../aiStore");
  const { UsageStatus } = await import("./UsageStatus");
  const view = render(<UsageStatus onOpenSettings={onOpenSettings} />);
  await act(async () => void ai.load());
  return view;
}
const group = () => document.getElementById("usage");
const chipNames = () => within(document.getElementById("chips")!).queryAllByRole("button").map((b) => b.getAttribute("aria-label"));

describe("T13.1 상태줄 사용량", () => {
  it("첫 확인 전에는 그리지 않고 조회도 하지 않는다", async () => {
    await show(new Promise(() => {}));
    expect(group()).toBeNull();
    expect(m.usage).not.toHaveBeenCalled();
  });

  it("확인이 끝나면 보일 연결만 조회해 높은 쪽 값을 많이 쓴 순서로 보인다", async () => {
    await show(Promise.resolve(overview(CONNS)));
    expect(chipNames()).toEqual(["Claude 92% 사용", "OpenRouter 40% 사용", "Codex 31% 사용"]);
    expect(m.usage.mock.calls).toEqual([["claude", false], ["codex", false], ["openrouter", false]]);
  });

  it("상태줄 표시를 끈 연결은 빼고, 모두 끄면 묶음째 없다", async () => {
    const { unmount } = await show(Promise.resolve(overview(CONNS, { usageHidden: ["claude", "openrouter"] })));
    expect(chipNames()).toEqual(["Codex 31% 사용"]);
    unmount();
    m.usage.mockClear();
    await show(Promise.resolve(overview(CONNS, { usageHidden: ["claude", "codex", "agy", "openrouter"] })));
    expect(group()).toBeNull();
    expect(m.usage).not.toHaveBeenCalled();
  });

  it("링크만 있으면 사용 글자만 남고, 링크를 열지 못해도 화면은 그대로다", async () => {
    m.openLink.mockRejectedValueOnce(new AppError("E_IPC", "settings_open_link E_IPC", { cmd: "settings_open_link" }));
    await show(Promise.resolve(overview([ANTHROPIC_KEY])));
    expect(chipNames()).toEqual([]);
    expect(screen.queryByRole("button", { name: "사용량 새로고침" })).not.toBeInTheDocument();
    await userEvent.click(screen.getByText("사용"));
    await userEvent.click(screen.getByRole("button", { name: "Anthropic 사용량 페이지 열기" }));
    expect(m.openLink).toHaveBeenCalledExactlyOnceWith("usage:anthropic");
    expect(screen.getByRole("dialog", { name: "AI 사용량" })).toBeInTheDocument();
  });

  it("새로고침은 보일 연결을 바로 다시 조회한다", async () => {
    await show(Promise.resolve(overview([conn("claude")])));
    m.usage.mockClear();
    await userEvent.click(screen.getByRole("button", { name: "사용량 새로고침" }));
    expect(m.usage.mock.calls).toEqual([["claude", true]]);
  });

  it("화면에서 떼면 창이 다시 활성이 돼도 조회하지 않는다", async () => {
    const { unmount } = await show(Promise.resolve(overview([conn("claude")])));
    unmount();
    m.usage.mockClear();
    window.dispatchEvent(new Event("focus"));
    expect(m.usage).not.toHaveBeenCalled();
  });
});

describe("T26.3 팝업 표시 설정 링크", () => {
  const dialog = () => screen.queryByRole("dialog", { name: "AI 사용량" });
  const settingsLink = () => screen.queryByRole("button", { name: "표시 설정" });
  const chip = () => screen.getByRole("button", { name: "Claude 92% 사용" });

  it("누르면 팝업을 닫고 콜백을 한 번 부른다", async () => {
    const onOpenSettings = vi.fn();
    await show(Promise.resolve(overview([conn("claude")])), onOpenSettings);
    await userEvent.click(chip());
    await userEvent.click(settingsLink()!);
    expect(dialog()).toBeNull();
    expect(onOpenSettings).toHaveBeenCalledOnce();
  });

  it("콜백이 없으면 링크를 그리지 않는다", async () => {
    await show(Promise.resolve(overview([conn("claude")])));
    await userEvent.click(chip());
    expect(dialog()).toBeInTheDocument();
    expect(settingsLink()).toBeNull();
  });

  it("키보드 Enter 로도 열고, 포커스는 연 칩으로 돌아간다", async () => {
    const onOpenSettings = vi.fn();
    await show(Promise.resolve(overview([conn("claude")])), onOpenSettings);
    chip().focus();
    await userEvent.keyboard("{Enter}");
    settingsLink()!.focus();
    await userEvent.keyboard("{Enter}");
    expect(dialog()).toBeNull();
    expect(onOpenSettings).toHaveBeenCalledOnce();
    expect(chip()).toHaveFocus();
  });
});
