import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { settings } from "../ipc";
import { makeOverview } from "../ipc/overview.testkit";

const m = vi.hoisted(() => ({
  app: { version: vi.fn() },
  update: { check: vi.fn() },
  smoke: { ready: vi.fn() },
  settings: { get: vi.fn(), setGeneral: vi.fn() },
}));

vi.mock("../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../ipc")>()),
  ...m,
}));

type General = settings.General;
const general = (language: General["language"]): General => ({ theme: "system", chatFont: "medium", spellcheck: true, autoUpdate: false, language });

/** aiStore·generalStore·화면 언어는 모듈 상태라 시험마다 새로 불러온다. */
async function freshFrame(language: General["language"]) {
  vi.resetModules();
  m.settings.get.mockResolvedValueOnce(makeOverview({ general: general(language) }));
  const { AppFrame } = await import("./AppFrame");
  const store = await import("../features/settings");
  return { AppFrame, store };
}

const root = document.documentElement;

beforeEach(() => {
  m.app.version.mockReset().mockResolvedValue("0.0.1");
  m.update.check.mockReset().mockResolvedValue({ status: "none" });
  m.smoke.ready.mockReset().mockResolvedValue(undefined);
  m.settings.get.mockReset();
  m.settings.setGeneral.mockReset().mockImplementation(async (g: General) => g);
  root.lang = "";
});

describe("AppFrame 화면 언어(F14 T14.2·T14.3)", () => {
  it("설정 system + OS en-US → 탭 줄·화면·html lang 이 English", async () => {
    vi.spyOn(navigator, "language", "get").mockReturnValue("en-US");
    const { AppFrame } = await freshFrame("system");
    render(<AppFrame />);
    const nav = within(await screen.findByRole("navigation", { name: "Navigation" }));
    expect(nav.getByRole("button", { name: "Home", current: "page" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Home" })).toBeInTheDocument();
    expect(root.lang).toBe("en");
  });

  it("ko → en 저장 → 탭 줄·열린 화면·열린 설정 창 글과 html lang 이 바로 바뀐다", async () => {
    const { AppFrame, store } = await freshFrame("ko");
    render(<AppFrame />);
    await act(() => Promise.resolve());
    expect(root.lang).toBe("ko");
    await userEvent.click(screen.getByRole("button", { name: "설정" }));
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByRole("heading", { name: "설정" })).toBeInTheDocument();

    await act(() => store.setGeneral(general("en")));

    expect(root.lang).toBe("en");
    const nav = within(screen.getByRole("navigation", { name: "Navigation" }));
    expect(nav.getByRole("button", { name: "Home", current: "page" })).toBeInTheDocument();
    expect(nav.getByRole("button", { name: "Editor" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Home" })).toBeInTheDocument();
    expect(dialog.getByRole("heading", { name: "Settings" })).toBeInTheDocument();
    expect(dialog.getByRole("navigation", { name: "Settings sections" })).toBeInTheDocument();
    expect(screen.queryByText("홈")).not.toBeInTheDocument();
  });
});
