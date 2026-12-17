import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { fonts, presets, projects, type Opened } from "../../ipc";
import { format, setLanguage } from "../../ui/messages";
import { StatusSlots, useStatusTarget } from "../../ui/statusSlot";
import { EditorScreen } from "./index";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { open: vi.fn(), list: vi.fn(), reapply: vi.fn(), saveDesign: vi.fn(), history: vi.fn() },
  presets: { list: vi.fn(), get: vi.fn() },
  templates: { save: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn(), listPc: vi.fn(), copyPc: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const ID = "aaaaaaaaaaaaaaaa";
const OTHER = "bbbbbbbbbbbbbbbb";
const PRESET = { id: "p1", name: "세로", w: 1080, h: 1920, safeMargin: { top: 50, bottom: 50, left: 50, right: 50 } } as Preset;
const META = { v: 1, id: ID, name: "가을 정기세일", presetSourceId: "p1", preset: PRESET } as ProjectMeta;
const OPENED: Opened = { meta: META, design: basic as Design };
const user = userEvent.setup();

/** 살아 있는 ResizeObserver 알림 함수들 — 브라우저가 칸 크기 변화를 알리는 것을 시험이 대신 부른다. */
const observers = new Set<ResizeObserverCallback>();
const notifyResize = () => act(() => observers.forEach((cb) => cb([], {} as ResizeObserver)));

beforeAll(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(private cb: ResizeObserverCallback) {}
      observe() {
        observers.add(this.cb);
      }
      disconnect() {
        observers.delete(this.cb);
      }
    },
  );
  HTMLElement.prototype.setPointerCapture ??= () => undefined;
});
afterAll(() => vi.unstubAllGlobals());

beforeEach(() => {
  vi.clearAllMocks();
  observers.clear();
  vi.mocked(projects.open).mockImplementation(async (id) => ({ ...OPENED, meta: { ...META, id } }));
  vi.mocked(projects.history).mockResolvedValue({ chat: [], canUndo: false });
  vi.mocked(presets.list).mockResolvedValue([{ id: "p1", name: PRESET.name, w: 1080, h: 1920, orientation: "portrait" }]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
});

/** shell 상태줄 대신: 오른쪽 자리만 있는 막대. */
function Bar() {
  return <footer data-testid="status" ref={useStatusTarget("right")} />;
}

function Frame({ children }: { children: ReactNode }) {
  return (
    <StatusSlots>
      {children}
      <Bar />
    </StatusSlots>
  );
}

/** 가운데 칸 폭(px). 시안 1080 폭이 배율 p% 로 꼭 들어가는 폭 = 안쪽 여백 48 + 1080·p/100, 높이는 넉넉히. */
let boxWidth = 0;
const fitTo = (percent: number) => {
  boxWidth = 48 + (1080 * percent) / 100;
  notifyResize();
};

/** 편집기가 그려질 때까지 기다린 뒤 레이아웃 없는 jsdom 대신 가운데 칸 크기를 정한다. */
async function ready() {
  await screen.findByRole("heading", { name: META.name });
  const box = screen.getByTestId("canvas");
  Object.defineProperty(box, "clientWidth", { get: () => boxWidth });
  Object.defineProperty(box, "clientHeight", { get: () => 5000 });
}

async function open() {
  const view = render(<EditorScreen title="편집" projectId={ID} navigate={vi.fn()} />, { wrapper: Frame });
  await ready();
  return view;
}

const bar = () => within(screen.getByRole("group", { name: "확대 비율" }));
const stageWidth = () => parseFloat(screen.getByTestId("stage").style.width);
const shownValue = () => screen.getByTestId("status").querySelector("output")!.textContent;

describe("편집기 확대·축소 (T23.2 맞춤 복귀·가운데 칸 크기 변화)", () => {
  it("확대 묶음은 상태줄 오른쪽 자리에 −·슬라이더·+·n%·맞춤 순서로 그린다", async () => {
    await open();
    fitTo(30);
    expect(screen.getByTestId("status")).toContainElement(screen.getByRole("group", { name: "확대 비율" }));
    const group = screen.getByRole("group", { name: "확대 비율" });
    const names = [...group.querySelectorAll("button, input")].map((el) => el.getAttribute("aria-label") ?? el.textContent);
    expect(names).toEqual(["축소", "확대 비율", "확대", "맞춤"]);
    expect(shownValue()).toBe("30%");
    expect(bar().getByRole("slider")).toHaveAttribute("aria-valuetext", "30%");
  });

  it("맞춤이면 가운데 칸 크기가 바뀔 때마다 다시 맞춘다", async () => {
    await open();
    fitTo(30);
    expect(stageWidth()).toBeCloseTo(324);
    fitTo(40);
    expect(stageWidth()).toBeCloseTo(432);
    expect(shownValue()).toBe("40%");
  });

  it("손 배율이면 칸 크기가 바뀌어도 유지하고, 맞춤을 누르면 지금 칸의 맞춤 배율로 돌아간다", async () => {
    await open();
    fitTo(30);
    await user.click(bar().getByRole("button", { name: "확대" }));
    await user.click(bar().getByRole("button", { name: "확대" }));
    expect(shownValue()).toBe("50%");
    expect(stageWidth()).toBeCloseTo(540);
    fitTo(40);
    expect(shownValue()).toBe("50%");
    expect(stageWidth()).toBeCloseTo(540);
    await user.click(bar().getByRole("button", { name: "맞춤" }));
    expect(shownValue()).toBe("40%");
    expect(stageWidth()).toBeCloseTo(432);
    fitTo(30);
    expect(shownValue()).toBe("30%");
  });

  it("슬라이더로 바꾼 값도 손 배율이라 칸 크기 변화에 유지된다", async () => {
    await open();
    fitTo(30);
    // jsdom 은 range 화살표 키를 값으로 옮기지 않아 바뀐 값만 보낸다(키보드 조작은 T23.6).
    fireEvent.change(bar().getByRole("slider"), { target: { value: "75" } });
    expect(shownValue()).toBe("75%");
    expect(stageWidth()).toBeCloseTo(810);
    fitTo(60);
    expect(shownValue()).toBe("75%");
  });
});

describe("편집기 확대·축소 (T23.3 확대 상태 스크롤·끌기 좌표)", () => {
  const setPercent = (percent: number) => fireEvent.change(bar().getByRole("slider"), { target: { value: String(percent) } });

  it("배율 200% 면 캔버스가 가운데 칸보다 넓어 가로 스크롤이 생긴다", async () => {
    await open();
    fitTo(30);
    const box = screen.getByTestId("canvas");
    // jsdom 은 배치를 하지 않아 브라우저의 스크롤 폭(캔버스 + 안쪽 여백 48, 칸보다 작으면 칸 폭)을 대신 준다. 실제 배치는 캡처로 확인.
    Object.defineProperty(box, "scrollWidth", { get: () => Math.max(boxWidth, stageWidth() + 48) });
    expect(box.scrollWidth).toBe(box.clientWidth);
    setPercent(200);
    expect(shownValue()).toBe("200%");
    expect(box.scrollWidth).toBeGreaterThan(box.clientWidth);
  });

  it.each([200, 50, 10])("배율 %i% 에서도 같은 시안 이동량(화면 이동량 ÷ 배율, 정수 반올림)을 같은 값으로 저장한다", async (percent) => {
    vi.mocked(projects.saveDesign).mockResolvedValue(META);
    await open();
    fitTo(30);
    setPercent(percent);
    const hit = within(screen.getByTestId("stage")).getByRole("button", { name: "봄 시즌 세일" });
    const k = percent / 100;
    fireEvent.pointerDown(hit, { button: 0, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(hit, { clientX: 50.4 * k, clientY: 25.6 * k });
    fireEvent.pointerUp(hit);
    await waitFor(() => expect(vi.mocked(projects.saveDesign).mock.lastCall?.[1].elements[2]).toMatchObject({ x: 140, y: 226 }));
  });
});

describe("편집기 확대·축소 (T23.4 다시 열면·다시 들어오면 맞춤)", () => {
  it("다른 프로젝트를 다시 열면 손 배율을 버리고 맞춤으로 시작한다", async () => {
    const { rerender } = await open();
    fitTo(30);
    await user.click(bar().getByRole("button", { name: "확대" }));
    expect(shownValue()).toBe("40%");
    rerender(<EditorScreen title="편집" projectId={OTHER} navigate={vi.fn()} />);
    await ready();
    expect(vi.mocked(projects.open)).toHaveBeenLastCalledWith(OTHER);
    fitTo(30);
    expect(shownValue()).toBe("30%");
    expect(stageWidth()).toBeCloseTo(324);
  });

  it("편집기를 떠나면 확대 묶음이 상태줄에서 사라지고, 다시 들어오면 맞춤으로 시작한다", async () => {
    const first = await open();
    fitTo(30);
    await user.click(bar().getByRole("button", { name: "축소" }));
    expect(shownValue()).toBe("20%");
    first.unmount();
    expect(screen.queryByRole("group", { name: "확대 비율" })).toBeNull();
    await open();
    fitTo(30);
    expect(shownValue()).toBe("30%");
    expect(stageWidth()).toBeCloseTo(324);
  });
});

describe("편집기 확대·축소 (T23.6 키보드만으로 조작·두 언어)", () => {
  const zoomBar = () => within(screen.getByRole("group", { name: format("L_ZOOM") }));

  /** 문서 처음부터 Tab 만 눌러 `el` 에 닿는다. */
  async function tabTo(el: Element) {
    for (let i = 0; i < 300 && document.activeElement !== el; i++) await user.tab();
    expect(el).toHaveFocus();
  }

  it.each(["ko", "en"] as const)(
    "Tab 으로 −·슬라이더·+·맞춤 순서로 닿고 Enter/Space 로 동작한다 — 슬라이더는 화살표 키를 누르되 jsdom 에 range 기본 동작이 없어 브라우저가 낼 change 를 대신 보냄 (%s)",
    async (lang) => {
      setLanguage(lang);
      await open();
      fitTo(30);
      const out = zoomBar().getByRole("button", { name: format("L_ZOOM_OUT") });
      const range = zoomBar().getByRole("slider", { name: format("L_ZOOM") });
      const zoomIn = zoomBar().getByRole("button", { name: format("L_ZOOM_IN") });
      const fit = zoomBar().getByRole("button", { name: format("L_ZOOM_FIT") });
      expect(out).toHaveAccessibleName(lang === "ko" ? "축소" : "Zoom out");
      expect(out).toHaveAttribute("title", format("L_ZOOM_OUT"));
      expect(zoomIn).toHaveAttribute("title", format("L_ZOOM_IN"));

      await tabTo(out);
      await user.keyboard("{Enter}");
      expect(shownValue()).toBe("20%");

      await user.tab();
      expect(range).toHaveFocus();
      await user.keyboard("{ArrowRight}");
      fireEvent.change(range, { target: { value: "21" } });
      expect(range).toHaveAttribute("aria-valuetext", "21%");

      await user.tab();
      expect(zoomIn).toHaveFocus();
      await user.keyboard(" ");
      expect(shownValue()).toBe("31%");
      expect(range).toHaveAttribute("aria-valuetext", "31%");

      await user.tab();
      expect(fit).toHaveFocus();
      await user.keyboard("{Enter}");
      expect(shownValue()).toBe("30%");
      expect(stageWidth()).toBeCloseTo(324);
    },
  );
});
