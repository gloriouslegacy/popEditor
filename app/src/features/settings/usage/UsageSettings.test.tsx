import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, type settings } from "../../../ipc";
import { makeOverview } from "../../../ipc/overview.testkit";
import { formatError } from "../../../ui/messages";

type Provider = settings.UsageProvider;
type Conn = settings.ConnRow;
type Prefs = settings.UsagePrefs;

const m = vi.hoisted(() => ({ get: vi.fn(), usage: vi.fn(), setUsage: vi.fn(), openLink: vi.fn() }));
vi.mock("../../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../ipc")>()),
  settings: m,
}));

const conn = (id: Provider, over: Partial<Conn> = {}): Conn => ({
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
const CONNS = [conn("claude"), conn("codex"), conn("agy"), conn("openrouter", { group: "free", transport: "http", state: null })];
const DEFAULTS: Prefs = { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] };
const OVERVIEW = makeOverview({ rows: [], order: [], usage: DEFAULTS, badge: "none", defaultProvider: null, conns: CONNS });
const SAVE_FAILED = new AppError("E_SAVE", "settings_set_usage E_SAVE", { path: "settings.json" });

beforeEach(() => {
  m.get.mockReset().mockResolvedValue(OVERVIEW);
  m.setUsage.mockReset().mockImplementation(async (prefs: Prefs) => prefs);
  m.usage.mockReset().mockImplementation(async (provider: Provider): Promise<settings.UsageRow> => ({
    provider,
    windows: [{ kind: "weekly", usedPercent: 50, resetsAt: null, model: null, used: null, limit: null }],
    plan: null,
    fetchedAt: new Date().toISOString(),
    error: null,
    deferred: false,
    hidden: false,
  }));
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  return () => vi.unstubAllGlobals();
});

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. 상태줄이 함께 붙어 있어야 조회가 돈다. */
async function show() {
  vi.resetModules();
  const ai = await import("../aiStore");
  const { UsageStatus } = await import("./UsageStatus");
  const { UsageSettings } = await import("./UsageSettings");
  render(
    <>
      <UsageStatus />
      <UsageSettings />
    </>,
  );
  await act(async () => void ai.load());
}
const prefs = () => within(screen.getByTestId("usagePrefs"));
const sw = (name: string) => prefs().getByRole("switch", { name });
const option = (name: string) => prefs().getByRole("button", { name });
const chipNames = () => within(document.getElementById("chips")!).queryAllByRole("button").map((b) => b.getAttribute("aria-label"));

describe("T13.14 설정 사용량 묶음", () => {
  it("4종 설정이 기본값으로 보인다", async () => {
    await show();
    expect(sw("구독 사용량 조회")).toHaveAttribute("aria-checked", "true");
    expect(sw("구독 사용량 조회")).toHaveAccessibleDescription(/Claude·Antigravity 는 설치된 CLI 로/);
    expect(option("사용한 %")).toHaveAttribute("aria-pressed", "true");
    expect(option("남은 %")).toHaveAttribute("aria-pressed", "false");
    expect(option("간단히")).toHaveAttribute("aria-pressed", "true");
    for (const name of ["Claude", "Codex", "Antigravity", "OpenRouter"]) {
      expect(sw(`상태줄 표시 ${name}`)).toHaveAttribute("aria-checked", "true");
    }
  });

  it("바꾸면 바꾼 값을 저장하고 저장된 값으로 보인다", async () => {
    await show();
    await userEvent.click(option("남은 %"));
    expect(m.setUsage).toHaveBeenLastCalledWith({ ...DEFAULTS, usageDisplay: "remaining" });
    expect(option("남은 %")).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(option("자세히"));
    expect(m.setUsage).toHaveBeenLastCalledWith({ ...DEFAULTS, usageDisplay: "remaining", usageFormat: "verbose" });
    await userEvent.click(sw("상태줄 표시 Codex"));
    expect(m.setUsage).toHaveBeenLastCalledWith({ ...DEFAULTS, usageDisplay: "remaining", usageFormat: "verbose", usageHidden: ["codex"] });
    expect(sw("상태줄 표시 Codex")).toHaveAttribute("aria-checked", "false");
    expect(chipNames()).toEqual(["Claude 주간 50% 남음", "Antigravity 주간 50% 남음", "OpenRouter 50% 남음"]);
  });

  it("저장에 실패하면 저장 전 값으로 되돌리고 E_SAVE 를 보인다", async () => {
    await show();
    m.setUsage.mockRejectedValueOnce(SAVE_FAILED);
    await userEvent.click(option("남은 %"));
    expect(option("사용한 %")).toHaveAttribute("aria-pressed", "true");
    expect(prefs().getByRole("alert")).toHaveTextContent(formatError(SAVE_FAILED));
    await userEvent.click(option("자세히"));
    expect(prefs().queryByRole("alert")).not.toBeInTheDocument();
  });

  it("저장 중에 막힌 클릭은 직전 오류 문구를 지우지 않는다", async () => {
    await show();
    m.setUsage.mockRejectedValueOnce(SAVE_FAILED);
    await userEvent.click(option("남은 %"));
    const { setUsage } = await import("./usageStore");
    m.setUsage.mockReturnValueOnce(new Promise(() => {}));
    await act(async () => void setUsage({ ...DEFAULTS, usageFormat: "verbose" }));
    await userEvent.click(option("남은 %"));
    expect(m.setUsage).toHaveBeenCalledTimes(2);
    expect(prefs().getByRole("alert")).toHaveTextContent(formatError(SAVE_FAILED));
  });

  it("T13.12 구독 사용량 조회를 끄면 상태줄에서 Claude·Codex·Antigravity 가 빠지고 OpenRouter 는 남으며 다시 묻지 않는다", async () => {
    await show();
    expect(chipNames()).toHaveLength(4);
    m.usage.mockClear();
    await userEvent.click(sw("구독 사용량 조회"));
    expect(m.setUsage).toHaveBeenLastCalledWith({ ...DEFAULTS, subUsage: false });
    expect(chipNames()).toEqual(["OpenRouter 50% 사용"]);
    expect(m.usage).not.toHaveBeenCalled();
  });

  it("스위치는 키보드로 켜고 끈다", async () => {
    await show();
    sw("구독 사용량 조회").focus();
    await userEvent.keyboard(" ");
    expect(sw("구독 사용량 조회")).toHaveAttribute("aria-checked", "false");
    await userEvent.keyboard("{Enter}");
    expect(sw("구독 사용량 조회")).toHaveAttribute("aria-checked", "true");
    expect(m.setUsage.mock.calls.map(([p]) => (p as Prefs).subUsage)).toEqual([false, true]);
  });
});
