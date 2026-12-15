import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { settings } from "../ipc";
import { makeOverview } from "../ipc/overview.testkit";

const m = vi.hoisted(() => ({ settings: { get: vi.fn(), setGeneral: vi.fn() } }));

vi.mock("../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../ipc")>()),
  ...m,
}));

type General = settings.General;
const general = (over: Partial<General>): General => ({ theme: "system", chatFont: "medium", spellcheck: true, autoUpdate: true, language: "system", ...over });

/** OS 밝기 모의. setDark 가 구독자에게 change 를 보낸다. */
function mockOs(dark: boolean) {
  const listeners = new Set<() => void>();
  const os = {
    get matches() {
      return dark;
    },
    addEventListener: vi.fn((_: string, l: () => void) => listeners.add(l)),
    removeEventListener: vi.fn((_: string, l: () => void) => listeners.delete(l)),
  };
  const original = window.matchMedia;
  window.matchMedia = vi.fn((query: string) => {
    expect(query).toBe("(prefers-color-scheme: dark)");
    return os as unknown as MediaQueryList;
  });
  return {
    listeners,
    restore: () => (window.matchMedia = original),
    setDark: (next: boolean) => {
      dark = next;
      act(() => listeners.forEach((l) => l()));
    },
  };
}

/** generalStore·aiStore 는 모듈 상태라 테스트마다 새로 불러온다. */
async function fresh(start: General) {
  vi.resetModules();
  m.settings.get.mockResolvedValueOnce(makeOverview({ general: start }));
  const store = await import("../features/settings");
  const { useGeneralAttrs } = await import("./useGeneralAttrs");
  await act(() => store.loadAiOverview());
  return { store, useGeneralAttrs };
}

const root = document.documentElement;

describe("useGeneralAttrs — 테마·대화 글자 크기 화면 적용(T12.11·T12.24)", () => {
  let os: ReturnType<typeof mockOs>;

  beforeEach(() => {
    m.settings.get.mockReset();
    m.settings.setGeneral.mockReset();
    delete root.dataset.theme;
    delete root.dataset.chatFont;
  });

  afterEach(() => os.restore());

  it("system 이면 OS 밝기를 따르고 바뀌면 바로 반영", async () => {
    os = mockOs(true);
    const { useGeneralAttrs } = await fresh(general({ theme: "system" }));
    renderHook(() => useGeneralAttrs());
    expect(root.dataset.theme).toBe("dark");
    os.setDark(false);
    expect(root.dataset.theme).toBe("light");
    os.setDark(true);
    expect(root.dataset.theme).toBe("dark");
  });

  it("명시 테마는 OS 를 보지 않는다", async () => {
    os = mockOs(true);
    const { useGeneralAttrs } = await fresh(general({ theme: "light" }));
    renderHook(() => useGeneralAttrs());
    expect(root.dataset.theme).toBe("light");
    expect(os.listeners.size).toBe(0);
    os.setDark(false);
    os.setDark(true);
    expect(root.dataset.theme).toBe("light");
  });

  it("언마운트·명시 테마로 바꿀 때 OS 구독을 푼다", async () => {
    os = mockOs(false);
    const { store, useGeneralAttrs } = await fresh(general({ theme: "system" }));
    const first = renderHook(() => useGeneralAttrs());
    expect(os.listeners.size).toBe(1);
    first.unmount();
    expect(os.listeners.size).toBe(0);

    renderHook(() => useGeneralAttrs());
    m.settings.setGeneral.mockImplementationOnce(async (g: General) => g);
    await act(() => store.setGeneral(general({ theme: "dark" })));
    expect(os.listeners.size).toBe(0);
    expect(root.dataset.theme).toBe("dark");
  });

  it("글자 크기: 시작 값과 저장 성공 값을 data-chat-font 로", async () => {
    os = mockOs(false);
    const { store, useGeneralAttrs } = await fresh(general({ chatFont: "large" }));
    renderHook(() => useGeneralAttrs());
    expect(root.dataset.chatFont).toBe("large");
    m.settings.setGeneral.mockImplementationOnce(async (g: General) => g);
    await act(() => store.setGeneral(general({ chatFont: "small" })));
    expect(root.dataset.chatFont).toBe("small");
  });

  it("저장 실패면 화면 값은 그대로이고 오류는 부른 쪽으로", async () => {
    os = mockOs(false);
    const { store, useGeneralAttrs } = await fresh(general({ theme: "dark", chatFont: "medium" }));
    renderHook(() => useGeneralAttrs());
    const err = new Error("E_FORMAT");
    m.settings.setGeneral.mockRejectedValueOnce(err);
    await act(() => expect(store.setGeneral(general({ theme: "light", chatFont: "large" }))).rejects.toBe(err));
    expect(root.dataset.theme).toBe("dark");
    expect(root.dataset.chatFont).toBe("medium");
  });

  it("값을 받기 전에는 기본값(system·medium)", async () => {
    os = mockOs(false);
    vi.resetModules();
    const { useGeneralAttrs } = await import("./useGeneralAttrs");
    renderHook(() => useGeneralAttrs());
    expect(root.dataset.theme).toBe("light");
    expect(root.dataset.chatFont).toBe("medium");
  });
});

describe("pickLanguage — 설정 언어 → 화면 언어(F14, Rust Lang::from_tag 와 같은 규칙)", () => {
  it.each([
    ["system", "ko-KR", "ko"],
    ["system", "ko", "ko"],
    ["system", "en-US", "en"],
    ["system", "ja-JP", "en"],
    ["system", "", "en"],
    ["system", "KO-KR", "en"],
    ["ko", "en-US", "ko"],
    ["en", "ko-KR", "en"],
  ] as const)("%s + OS %j → %s", async (setting, os, want) => {
    const { pickLanguage } = await import("./useGeneralAttrs");
    expect(pickLanguage(setting, os)).toBe(want);
  });
});

describe("useGeneralAttrs — 화면 언어·html lang(F14 T14.2·T14.3)", () => {
  beforeEach(() => {
    m.settings.get.mockReset();
    m.settings.setGeneral.mockReset();
    root.lang = "";
  });

  it("system 이면 OS 언어(navigator.language), 저장으로 고정 언어로 바꾸면 바로 따라간다", async () => {
    vi.spyOn(navigator, "language", "get").mockReturnValue("en-US");
    const { store, useGeneralAttrs } = await fresh(general({ language: "system" }));
    const { getLanguage } = await import("../ui/messages");
    renderHook(() => useGeneralAttrs());
    expect(root.lang).toBe("en");
    expect(getLanguage()).toBe("en");
    m.settings.setGeneral.mockImplementationOnce(async (g: General) => g);
    await act(() => store.setGeneral(general({ language: "ko" })));
    expect(root.lang).toBe("ko");
    expect(getLanguage()).toBe("ko");
  });

  it("값을 받기 전에는 system(OS 언어)", async () => {
    vi.spyOn(navigator, "language", "get").mockReturnValue("ko-KR");
    vi.resetModules();
    const { useGeneralAttrs } = await import("./useGeneralAttrs");
    renderHook(() => useGeneralAttrs());
    expect(root.lang).toBe("ko");
  });
});
