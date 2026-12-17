import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { settings } from "../ipc";
import { makeOverview, subConn, subConns } from "../ipc/overview.testkit";

const m = vi.hoisted(() => ({
  app: { version: vi.fn() },
  update: { check: vi.fn() },
  smoke: { ready: vi.fn() },
  settings: { get: vi.fn(), usage: vi.fn(), openLink: vi.fn() },
}));

vi.mock("../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../ipc")>()),
  ...m,
}));

type Lang = settings.General["language"];

/** aiStore·사용량 저장소·화면 언어는 모듈 상태라 시험마다 새로 불러온다. */
async function showFrame(language: Lang) {
  vi.resetModules();
  const general = { theme: "system", chatFont: "medium", spellcheck: true, autoUpdate: false, language } as const;
  m.settings.get.mockResolvedValueOnce(makeOverview({ general, ...subConns(subConn("claude")) }));
  const { AppFrame } = await import("./AppFrame");
  render(<AppFrame />);
  await act(() => Promise.resolve());
  return waitFor(() => within(document.getElementById("chips")!).getAllByRole("button")[0]);
}

beforeEach(() => {
  m.app.version.mockReset().mockResolvedValue("0.0.1");
  m.update.check.mockReset().mockResolvedValue({ status: "none" });
  m.smoke.ready.mockReset().mockResolvedValue(undefined);
  m.settings.get.mockReset();
  m.settings.openLink.mockReset().mockResolvedValue(undefined);
  m.settings.usage.mockReset().mockImplementation(async (provider: settings.UsageProvider): Promise<settings.UsageRow> => ({
    provider,
    windows: [{ kind: "weekly", usedPercent: 40, resetsAt: null, model: null, used: null, limit: null }],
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

describe("T26.3 사용량 팝업 표시 설정 → 설정 창 사용량 묶음", () => {
  it("팝업이 닫히고 AI 절의 사용량 제목이 스크롤·포커스되며, 닫으면 칩으로 돌아간다", async () => {
    const scroll = vi.spyOn(Element.prototype, "scrollIntoView");
    const chip = await showFrame("ko");
    await userEvent.click(chip);
    await userEvent.click(screen.getByRole("button", { name: "표시 설정" }));

    expect(screen.queryByRole("dialog", { name: "AI 사용량" })).toBeNull();
    const win = within(screen.getByRole("dialog", { name: "설정" }));
    expect(win.getByRole("button", { name: "AI", current: "page" })).toBeInTheDocument();
    const title = win.getByRole("heading", { name: "사용량", level: 3 });
    expect(title).toHaveFocus();
    expect(scroll).toHaveBeenCalledWith({ block: "start" });

    await userEvent.click(win.getByRole("button", { name: "닫기" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chip).toHaveFocus();
  });
});

describe("T26.4 키보드·두 언어", () => {
  it("English: Enter 로 팝업·링크를 열고 Esc 로 닫으면 칩으로 돌아간다", async () => {
    const chip = await showFrame("en");
    chip.focus();
    await userEvent.keyboard("{Enter}");
    screen.getByRole("button", { name: "Display settings" }).focus();
    await userEvent.keyboard("{Enter}");

    expect(screen.queryByRole("dialog", { name: "AI usage" })).toBeNull();
    const win = within(screen.getByRole("dialog", { name: "Settings" }));
    expect(win.getByRole("heading", { name: "Usage", level: 3 })).toHaveFocus();

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chip).toHaveFocus();
  });
});
