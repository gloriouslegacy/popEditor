import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { settings } from "../../../ipc";
import { UsageBar } from "./UsageBar";
import type { UsageData } from "./UsagePopup";

type Provider = settings.UsageProvider;
type Row = settings.UsageRow;

const NOW = Date.parse("2026-12-14T12:00:00Z");
const at = (minutes: number) => new Date(NOW + minutes * 60_000).toISOString();
const NO_COUNT = { model: null, used: null, limit: null } as const;
const week = (provider: Provider, usedPercent: number): Row => ({
  provider,
  windows: [{ kind: "weekly", usedPercent, resetsAt: at(275), ...NO_COUNT }],
  plan: null,
  fetchedAt: at(-10),
  error: null,
  deferred: false,
  hidden: false,
});
const ROWS = { claude: week("claude", 92), codex: week("codex", 84), openrouter: week("openrouter", 40), agy: week("agy", 31) };
const PREFS: settings.UsagePrefs = { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] };

/** jsdom 은 크기를 재지 않아 관찰 대상(data-fit)마다 폭을 넣어 준다. */
let observers: { notify: ResizeObserverCallback; targets: Element[] }[] = [];
const WIDTHS = { label: 30, refresh: 30, more: 20, claude: 50, codex: 50, openrouter: 50, agy: 50 };
const setWidth = (area: number) => {
  const widths: Record<string, number> = { ...WIDTHS, area };
  act(() => {
    for (const { notify, targets } of observers) {
      const entries = targets.map((target) => ({ target, borderBoxSize: [{ inlineSize: widths[(target as HTMLElement).dataset.fit!] }] }));
      notify(entries as unknown as ResizeObserverEntry[], {} as ResizeObserver);
    }
  });
};

beforeEach(() => {
  observers = [];
  vi.stubGlobal(
    "ResizeObserver",
    class {
      private entry: (typeof observers)[number];
      constructor(notify: ResizeObserverCallback) {
        this.entry = { notify, targets: [] };
        observers.push(this.entry);
      }
      observe(el: Element) {
        this.entry.targets.push(el);
      }
      disconnect() {
        this.entry.targets = [];
      }
    },
  );
  return () => vi.unstubAllGlobals();
});

const bar = (props: Partial<UsageData> = {}) => (
  <>
    <UsageBar
      providers={["claude", "codex", "agy", "openrouter"]}
      rows={ROWS}
      prefs={PREFS}
      links={[]}
      now={NOW}
      refreshing={false}
      onRefresh={() => {}}
      onOpenLink={() => {}}
      {...props}
    />
    <p>본문</p>
    <input aria-label="바깥 칸" />
  </>
);
const usage = () => within(document.getElementById("usage")!);
const chipNames = () => within(document.getElementById("chips")!).queryAllByRole("button").map((b) => b.getAttribute("aria-label"));
const chip = (name = "Claude 92% 사용") => screen.getByRole("button", { name });
const popup = () => screen.queryByRole("dialog", { name: "AI 사용량" });

describe("T13.9 좁은 창 접기", () => {
  it("자리가 모자라면 덜 쓴 연결부터 하나씩 +n 으로 접고, 하나도 안 들어가면 +n 만 남는다", () => {
    render(bar());
    setWidth(260);
    expect(chipNames()).toEqual(["Claude 92% 사용", "Codex 84% 사용", "OpenRouter 40% 사용", "Antigravity 31% 사용"]);
    expect(screen.queryByText(/^\+/)).not.toBeVisible();

    setWidth(259);
    expect(chipNames()).toEqual(["Claude 92% 사용", "Codex 84% 사용", "OpenRouter 40% 사용"]);
    expect(screen.getByText("+1")).toHaveAccessibleName("+1 · Antigravity 31% 사용");

    setWidth(129);
    expect(chipNames()).toEqual([]);
    expect(screen.getByText("+4")).toBeVisible();
    expect(screen.getByText("사용")).toBeVisible();

    setWidth(260);
    expect(chipNames()).toHaveLength(4);
  });

  it("칩 폭은 요구하지 않고 +n 만 남긴 폭 아래로는 줄지 않는다", () => {
    render(bar());
    setWidth(260);
    const area = document.getElementById("usage")!.parentElement!;
    expect(area.style.flexBasis).toBe("");
    expect(area.style.minWidth).toBe("80px");
  });
});

it.each([
  ["used", "사용"],
  ["remaining", "남음"],
] as const)("묶음 앞 글자의 접근성 이름은 보이는 글자로 시작한다(%s)", (usageDisplay, text) => {
  render(bar({ prefs: { ...PREFS, usageDisplay } }));
  expect(screen.getByText(text)).toHaveAccessibleName(`${text} · AI 사용량`);
});

describe("T13.9 팝업 열고 닫기", () => {
  it("키보드로 열면 포커스가 팝업으로, Esc 로 닫으면 누른 칩으로", async () => {
    render(bar());
    await userEvent.tab();
    expect(chip()).toHaveFocus();
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    expect(popup()).toHaveFocus();
    expect(chip("Codex 84% 사용")).toHaveAttribute("aria-expanded", "true");
    await userEvent.keyboard("{Escape}");
    expect(popup()).toBeNull();
    expect(chip("Codex 84% 사용")).toHaveFocus();
  });

  it("다시 누르거나 바깥을 누르면 닫히고 포커스는 칩으로", async () => {
    render(bar());
    await userEvent.click(chip());
    await userEvent.click(chip());
    expect(popup()).toBeNull();
    expect(chip()).toHaveFocus();

    await userEvent.click(chip());
    await userEvent.click(screen.getByText("본문"));
    expect(popup()).toBeNull();
    expect(chip()).toHaveFocus();
  });

  it("바깥 입력칸을 누르거나 Tab 으로 벗어나면 닫히고 포커스는 그 칸에 둔다", async () => {
    render(bar());
    await userEvent.click(chip());
    await userEvent.click(screen.getByLabelText("바깥 칸"));
    expect(popup()).toBeNull();
    expect(screen.getByLabelText("바깥 칸")).toHaveFocus();

    await userEvent.click(chip());
    await userEvent.tab();
    expect(popup()).not.toBeNull();
    await userEvent.tab();
    expect(popup()).toBeNull();
    expect(screen.getByLabelText("바깥 칸")).toHaveFocus();
  });

  it("열린 동안 누른 칩이 사라지면 보이는 첫 칩으로, 묶음이 숨었다 나오면 닫힌 채로", async () => {
    const { rerender } = render(bar());
    await userEvent.click(chip());
    rerender(bar({ providers: ["codex"] }));
    await userEvent.keyboard("{Escape}");
    expect(chip("Codex 84% 사용")).toHaveFocus();

    await userEvent.keyboard("{Enter}");
    rerender(bar({ providers: [] }));
    expect(document.getElementById("usage")).toBeNull();
    rerender(bar());
    expect(popup()).toBeNull();
  });
});

describe("T13.9 링크 줄", () => {
  it("대상 이름만 넘기고 주소는 화면에 두지 않는다", async () => {
    const onOpenLink = vi.fn();
    render(bar({ links: ["usage", "usage:anthropic", "usage:openai", "usage:google"], onOpenLink }));
    await userEvent.click(chip());
    for (const name of ["ChatGPT", "Anthropic", "OpenAI", "Google"]) {
      await userEvent.click(screen.getByRole("button", { name: `${name} 사용량 페이지 열기` }));
    }
    expect(onOpenLink.mock.calls).toEqual([["usage"], ["usage:anthropic"], ["usage:openai"], ["usage:google"]]);
    expect(document.body.innerHTML).not.toMatch(/https?:|href/);
  });

  it("링크만 있으면 `사용` 글자만 남고 키보드로 열린다", async () => {
    render(bar({ providers: [], links: ["usage"] }));
    expect(usage().getAllByRole("button")).toHaveLength(1);
    await userEvent.tab();
    expect(screen.getByText("사용")).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(within(popup()!).getAllByRole("button")).toHaveLength(1);
  });

  it("링크가 없으면 링크 줄을 두지 않는다", async () => {
    render(bar());
    await userEvent.click(chip());
    expect(document.getElementById("usageLinks")).toBeNull();
  });
});

describe("새로고침과 팝업 내용", () => {
  it("조회 중이면 새로고침을 눌러도 부르지 않는다", async () => {
    const onRefresh = vi.fn();
    const { rerender } = render(bar({ onRefresh }));
    await userEvent.click(chip());
    const buttons = screen.getAllByRole("button", { name: "사용량 새로고침" });
    expect(buttons).toHaveLength(2);
    for (const b of buttons) await userEvent.click(b);
    expect(onRefresh).toHaveBeenCalledTimes(2);

    rerender(bar({ onRefresh, refreshing: true }));
    for (const b of buttons) {
      expect(b).toHaveAttribute("aria-disabled", "true");
      await userEvent.click(b);
    }
    expect(onRefresh).toHaveBeenCalledTimes(2);
  });

  it("연결마다 이름·계정 종류·창·갱신 줄, 실패는 문구로 보인다", async () => {
    const rows = { claude: { ...ROWS.claude, plan: "Max", error: "failed" as const }, codex: { ...ROWS.codex, windows: [], error: "denied" as const } };
    render(bar({ rows, providers: ["claude", "codex", "agy"] }));
    await userEvent.click(chip("Claude 92% 사용, 새로 읽지 못함"));
    const items = within(popup()!).getAllByRole("listitem").map((li) => li.textContent);
    expect(items).toEqual([
      "ClaudeMax주간92%4시간 35분 뒤 초기화10분 전 갱신 · 새로 읽지 못했습니다",
      "CodexCodex 로 시안을 한 번 만들면 다시 읽습니다",
      "Antigravity사용량을 확인하고 있습니다",
    ]);
  });
});
