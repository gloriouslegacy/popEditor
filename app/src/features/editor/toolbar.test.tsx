import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { fonts, jobs, presets, projects, settings, type Opened } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { format, setLanguage } from "../../ui/messages";
import { loadAiOverview } from "../settings";
import { EditorScreen } from "./index";
import styles from "./Editor.module.css";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { open: vi.fn(), list: vi.fn(), reapply: vi.fn(), saveDesign: vi.fn(), history: vi.fn(), recordEdit: vi.fn() },
  presets: { list: vi.fn(), get: vi.fn() },
  templates: { save: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn(), listPc: vi.fn(), copyPc: vi.fn() },
  jobs: { edit: vi.fn(), cancel: vi.fn() },
  settings: { get: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const ID = "aaaaaaaaaaaaaaaa";
const DESIGN = basic as Design;
const PRESET = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, safeMargin: { top: 50, bottom: 50, left: 50, right: 50 } } as Preset;
const META = { v: 1, id: ID, name: "가을 정기세일", presetSourceId: "p1", preset: PRESET } as ProjectMeta;
const OPENED: Opened = { meta: META, design: DESIGN };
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
});
afterAll(() => vi.unstubAllGlobals());

beforeEach(() => {
  vi.clearAllMocks();
  observers.clear();
  vi.mocked(projects.open).mockResolvedValue(OPENED);
  vi.mocked(projects.history).mockResolvedValue({ chat: [], canUndo: false });
  vi.mocked(presets.list).mockResolvedValue([{ id: "p1", name: PRESET.name, w: 1080, h: 1920, orientation: "portrait" }]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
});

async function renderToolbar() {
  render(<EditorScreen title="편집" projectId={ID} navigate={vi.fn()} />);
  return (await screen.findByRole("heading", { name: META.name })).parentElement!;
}

describe("편집기 도구 줄 (T21.12)", () => {
  it("아이콘 단추는 글자 없이 아이콘만 두고 접근 이름으로 불린다", async () => {
    const bar = await renderToolbar();
    const reapply = within(bar).getByRole("button", { name: "최신 프리셋 다시 적용" });
    const undo = within(bar).getByRole("button", { name: "되돌리기" });
    for (const b of [reapply, undo]) {
      expect(b.textContent).toBe("");
      expect(b.querySelector("svg")).not.toBeNull();
    }
    expect(undo).toHaveAttribute("title", format("L_EDIT_UNDO_TITLE"));
  });

  it("English 에서도 아이콘 단추·토글 이름이 그 언어 문구다", async () => {
    act(() => setLanguage("en"));
    const bar = await renderToolbar();
    expect(within(bar).getByRole("button", { name: "Reapply latest preset" })).toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: "Undo" })).toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: "Edit panel", pressed: true })).toBeInTheDocument();
  });

  it("편집 패널 토글은 aria-pressed 로 상태를 알리고 오른쪽 패널을 접었다 편다", async () => {
    const bar = await renderToolbar();
    const toggle = within(bar).getByRole("button", { name: "편집" });
    const side = document.getElementById(toggle.getAttribute("aria-controls")!)!;
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(within(side).getByRole("heading", { name: "요소" })).toBeVisible();
    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    expect(side).not.toBeVisible();
    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(side).toBeVisible();
  });

  it("주 버튼은 출력 하나다", async () => {
    const bar = await renderToolbar();
    const primary = bar.querySelectorAll(`.${styles.primary}`);
    expect(primary).toHaveLength(1);
    expect(primary[0]).toHaveAccessibleName("출력");
  });

  it("편집 패널을 접으면 넓어진 캔버스 칸에 맞춰 배율을 다시 잰다", async () => {
    const bar = await renderToolbar();
    const toggle = within(bar).getByRole("button", { name: "편집" });
    const side = document.getElementById(toggle.getAttribute("aria-controls")!)!;
    // 레이아웃 없는 jsdom 대신 칸 폭을 정한다: 패널이 보이면 548, 접히면 그 폭만큼 넓은 848(안쪽 여백 48 빼면 500·800).
    const box = screen.getByTestId("canvas");
    Object.defineProperty(box, "clientWidth", { get: () => (side.hidden ? 848 : 548) });
    Object.defineProperty(box, "clientHeight", { get: () => 5000 });
    const stageWidth = () => parseFloat(screen.getByTestId("stage").style.width);
    notifyResize();
    expect(stageWidth()).toBeCloseTo(500);
    await user.click(toggle);
    notifyResize();
    expect(stageWidth()).toBeCloseTo(800);
    await user.click(toggle);
    notifyResize();
    expect(stageWidth()).toBeCloseTo(500);
  });
});

describe("빠른 서식 (T21.13)", () => {
  const FAMILIES: fonts.FontFamily[] = [
    { family: "Pretendard", weights: [400, 600, 700], source: "builtin", files: [] },
    { family: "Noto Sans KR", weights: [400, 900], source: "builtin", files: [] },
    { family: "Arial MT", weights: [400], source: "upload", files: [] },
    { family: "Heavy Sans", weights: [700, 900], source: "builtin", files: [] },
  ];
  beforeEach(() => {
    vi.mocked(fonts.list).mockResolvedValue(FAMILIES);
    vi.mocked(fonts.listPc).mockResolvedValue([{ id: "b1", family: "Arial", weight: 400, hangul: false, variable: false }]);
  });

  /** 도구 줄·오른쪽 편집 패널과, 요소 목록에서 이름으로 고르기. */
  async function setup() {
    const bar = await renderToolbar();
    const side = document.getElementById(within(bar).getByRole("button", { name: "편집" }).getAttribute("aria-controls")!)!;
    const pick = (name: string, nth = 0) => user.click(within(side).getAllByRole("button", { name })[nth]);
    const size = () => within(bar).getByRole("textbox", { name: "글자 크기" });
    const bold = () => within(bar).getByRole("button", { name: "굵게" });
    const font = (box: HTMLElement) => within(box).getByRole("button", { name: "폰트" });
    return { bar, side, pick, size, bold, font };
  }
  const retype = async (box: HTMLElement, text: string) => {
    await user.clear(box);
    await user.type(box, `${text}{Enter}`);
  };

  it("글자 요소를 골랐을 때만 폰트·크기·굵게가 보인다", async () => {
    const { bar, pick, size, bold, font } = await setup();
    const quick = () => within(bar).queryByRole("button", { name: "굵게" });
    expect(quick()).toBeNull();
    await pick("이미지");
    expect(quick()).toBeNull();
    await pick("도형");
    expect(quick()).toBeNull();
    await pick("봄 시즌 세일");
    expect(size()).toHaveValue("96");
    expect(font(bar)).toHaveTextContent("Pretendard");
    expect(bold()).toHaveAttribute("aria-pressed", "true");
  });

  it("크기 범위 밖은 속성 패널과 같은 오류로 거부하고 지금 값으로 돌린다, 범위 안이면 패널 값도 바뀐다", async () => {
    const { bar, side, pick, size } = await setup();
    await pick("봄 시즌 세일");
    await retype(size(), "2001");
    const err = within(bar).getByRole("alert");
    expect(err).toHaveTextContent("E_RANGE: 글자 크기은(는) 1~2000 사이여야 합니다");
    expect(size()).toHaveValue("96");
    expect(size()).toHaveAttribute("aria-invalid", "true");
    const panelSize = within(side).getByLabelText<HTMLInputElement>("글자 크기");
    await retype(panelSize, "2001");
    expect(within(side).getByRole("alert")).toHaveTextContent(err.textContent!);
    await retype(size(), "120");
    expect(within(bar).queryByRole("alert")).toBeNull();
    expect(panelSize).toHaveValue("120");
  });

  it("굵게는 400↔700 이고 속성 패널 굵기와 같다, 700 이 없는 패밀리면 끈다", async () => {
    const { side, pick, bold } = await setup();
    await pick("29,900원");
    const weight = within(side).getByLabelText<HTMLSelectElement>("굵기");
    expect(bold()).toHaveAttribute("aria-pressed", "false");
    await user.click(bold());
    expect(bold()).toHaveAttribute("aria-pressed", "true");
    expect(weight).toHaveValue("700");
    await user.click(bold());
    expect(bold()).toHaveAttribute("aria-pressed", "false");
    expect(weight).toHaveValue("400");
    await user.click(within(side).getByRole("button", { name: "폰트" }));
    await user.click(await screen.findByRole("button", { name: "Noto Sans KR" }));
    expect(bold()).toBeDisabled();
    expect(bold()).toHaveAttribute("title", "Noto Sans KR 700 (없음)");
  });

  it("400 이 없는 패밀리면 굵게를 끈다 — 끄면 (없음) 400 이 되므로", async () => {
    const { bar, pick, bold, font } = await setup();
    await pick("봄 시즌 세일");
    expect(bold()).toBeEnabled();
    await user.click(font(bar));
    await user.click(await screen.findByRole("button", { name: "Heavy Sans" }));
    expect(bold()).toHaveAttribute("aria-pressed", "true");
    expect(bold()).toBeDisabled();
    expect(bold()).toHaveAttribute("title", "Heavy Sans 400 (없음)");
  });

  it("속성 패널에서 크기를 고치면 도구 줄의 크기 오류가 사라진다", async () => {
    const { bar, side, pick, size } = await setup();
    await pick("봄 시즌 세일");
    await retype(size(), "2001");
    expect(within(bar).getByRole("alert")).toBeInTheDocument();
    await retype(within(side).getByLabelText("글자 크기"), "120");
    expect(within(bar).queryByRole("alert")).toBeNull();
    expect(size()).toHaveValue("120");
    expect(size()).toHaveAttribute("aria-invalid", "false");
  });

  it("폰트를 바꾸면 속성 패널 값도 같다 — PC 폰트는 처음 쓸 때 한 번 복사한 값으로", async () => {
    vi.mocked(fonts.copyPc).mockResolvedValue({ family: "Arial MT", weight: 400 });
    const { bar, side, pick, font } = await setup();
    await pick("29,900원");
    await user.click(font(bar));
    await user.click(await screen.findByRole("button", { name: "Noto Sans KR" }));
    expect(font(bar)).toHaveTextContent("Noto Sans KR");
    expect(font(side)).toHaveTextContent("Noto Sans KR");
    await user.click(font(bar));
    await user.click(await screen.findByRole("button", { name: format("L_FONT_ROW", { name: "Arial", weights: "400" }) }));
    await waitFor(() => expect(font(side)).toHaveTextContent("Arial MT"));
    expect(font(bar)).toHaveTextContent("Arial MT");
    expect(fonts.copyPc).toHaveBeenCalledExactlyOnceWith("b1");
  });

  describe("PC 폰트 복사 잠금은 도구 줄·속성 패널이 하나", () => {
    const PC_ROW = format("L_FONT_ROW", { name: "Arial", weights: "400" });
    let resolve!: (v: fonts.PcCopy) => void;
    beforeEach(() => {
      vi.mocked(fonts.copyPc).mockReturnValue(new Promise((r) => (resolve = r)));
    });
    /** 두 곳의 폰트·굵게(굵기)·크기 칸이 모두 잠겼는지. 굵게는 풀려도 패밀리 굵기에 따라 꺼질 수 있어 잠김만 본다. */
    const expectLocked = (bar: HTMLElement, side: HTMLElement, locked: boolean) => {
      for (const box of [bar, side]) {
        const picker = within(box).getByRole("button", { name: "폰트" });
        if (locked) expect(picker).toHaveAttribute("aria-disabled", "true");
        else expect(picker).not.toHaveAttribute("aria-disabled");
        expect(within(box).getByRole("textbox", { name: "글자 크기" })).toHaveProperty("disabled", locked);
      }
      if (locked) expect(within(bar).getByRole("button", { name: "굵게" })).toBeDisabled();
      expect(within(side).getByLabelText("굵기")).toHaveProperty("disabled", locked);
    };

    it("도구 줄에서 복사 중이면 속성 패널도 잠기고, 끝나면 그 사이 바꾼 값은 남고 폰트만 바뀐다", async () => {
      const { bar, side, pick, font } = await setup();
      await pick("29,900원");
      await user.click(font(bar));
      await user.click(await screen.findByRole("button", { name: PC_ROW }));
      expectLocked(bar, side, true);
      await retype(within(side).getByLabelText("X"), "12");
      resolve({ family: "Arial MT", weight: 400 });
      await waitFor(() => expect(font(side)).toHaveTextContent("Arial MT"));
      expect(within(side).getByLabelText("X")).toHaveValue("12");
      expect(font(bar)).toHaveTextContent("Arial MT");
      expectLocked(bar, side, false);
    });

    it("속성 패널에서 복사 중이면 도구 줄도 잠긴다", async () => {
      const { bar, side, pick, bold, font } = await setup();
      await pick("29,900원");
      await user.click(font(side));
      await user.click(await screen.findByRole("button", { name: PC_ROW }));
      expectLocked(bar, side, true);
      resolve({ family: "Pretendard", weight: 400 });
      await waitFor(() => expectLocked(bar, side, false));
      expect(bold()).toBeEnabled();
      expect(fonts.copyPc).toHaveBeenCalledExactlyOnceWith("b1");
    });

    it("T24.4 복사 중에는 정렬 단추도 꺼지고 끝나면 켜진다", async () => {
      const { bar, side, pick, font } = await setup();
      await pick("29,900원");
      const aligns = () => within(within(bar).getByRole("group", { name: "글자 정렬" })).getAllByRole("button");
      await user.click(font(side));
      await user.click(await screen.findByRole("button", { name: PC_ROW }));
      for (const b of aligns()) expect(b).toBeDisabled();
      resolve({ family: "Arial MT", weight: 400 });
      await waitFor(() => expect(font(bar)).toHaveTextContent("Arial MT"));
      for (const b of aligns()) expect(b).toBeEnabled();
    });
  });
});

describe("글자 정렬 (F24)", () => {
  const group = (bar: HTMLElement) => within(bar).queryByRole("group", { name: "글자 정렬" });
  const pressed = (bar: HTMLElement) =>
    within(group(bar)!)
      .getAllByRole("button", { pressed: true })
      .map((b) => b.getAttribute("aria-label"));

  async function setup() {
    const bar = await renderToolbar();
    const side = document.getElementById(within(bar).getByRole("button", { name: "편집" }).getAttribute("aria-controls")!)!;
    return { bar, pick: (name: string) => user.click(within(side).getAllByRole("button", { name })[0]) };
  }

  it("T24.1 세 단추는 이름 있는 묶음이고 지금 정렬 값인 단추만 눌려 있다, 누르면 그 값으로 바뀐다", async () => {
    const { bar, pick } = await setup();
    await pick("봄 시즌 세일");
    expect(within(group(bar)!).getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual(["왼쪽 정렬", "가운데 정렬", "오른쪽 정렬"]);
    expect(pressed(bar)).toEqual(["가운데 정렬"]);
    await pick("29,900원");
    expect(pressed(bar)).toEqual(["왼쪽 정렬"]);
    await user.click(within(group(bar)!).getByRole("button", { name: "오른쪽 정렬" }));
    expect(pressed(bar)).toEqual(["오른쪽 정렬"]);
    await pick("봄 시즌 세일");
    expect(pressed(bar)).toEqual(["가운데 정렬"]);
  });

  it("T24.3 글자 요소가 아니거나 고른 것이 없으면 정렬 단추가 없다", async () => {
    const { bar, pick } = await setup();
    expect(group(bar)).toBeNull();
    await pick("이미지");
    expect(group(bar)).toBeNull();
    await pick("도형");
    expect(group(bar)).toBeNull();
  });

  it("T24.2 누른 정렬 값이 그 글자 요소 align 으로 자동 저장되고 캔버스 줄 위치도 그 값을 따른다", async () => {
    const LINE_X = { left: 0, center: 50, right: 100 };
    vi.mocked(fonts.layout).mockImplementation(async (texts) =>
      texts.map(({ content, family, weight, align }) => {
        const range = { start: 0, end: new TextEncoder().encode(content).length };
        const run = { font: { family, weight }, textRange: range, width: 10, glyphs: [] };
        return { lines: [{ textRange: range, x: LINE_X[align], baselineY: 20, width: 10, runs: [run] }], contentHeight: 0, fallback: false };
      }),
    );
    // jsdom 에는 FontFace 가 없어 캔버스가 글자를 그리지 않는다 — 로드만 성공시킨다(afterAll 이 되돌림).
    vi.stubGlobal("FontFace", class {
      load() {
        return Promise.resolve(this);
      }
    });
    Object.defineProperty(document, "fonts", { value: { add: vi.fn() }, configurable: true });
    vi.mocked(fonts.list).mockResolvedValue([
      { family: "Pretendard", weights: [400, 700], source: "builtin", files: [400, 700].map((weight) => ({ weight, asset: `builtin-fonts/P-${weight}.otf` })) },
    ]);
    vi.mocked(projects.saveDesign).mockResolvedValue(META);
    const line = () => within(screen.getByTestId("canvas")).getByText("29,900원", { selector: "tspan" }).parentElement;
    const { bar, pick } = await setup();
    await pick("29,900원");
    await waitFor(() => expect(line()).toHaveAttribute("x", "-20"));
    await user.click(within(group(bar)!).getByRole("button", { name: "오른쪽 정렬" }));
    await waitFor(() => expect(line()).toHaveAttribute("x", "80"));
    expect(fonts.layout).toHaveBeenLastCalledWith([expect.objectContaining({ content: "29,900원", align: "right" })]);
    const expected = structuredClone(DESIGN);
    Object.assign(expected.elements[3], { align: "right" });
    await waitFor(() => expect(vi.mocked(projects.saveDesign).mock.lastCall).toEqual([ID, expected]));
  });

  describe("AI 작업 중", () => {
    beforeAll(async () => {
      vi.mocked(settings.get).mockResolvedValue(makeOverview({ ...subConns(subConn("claude")), default: "claude" }));
      await loadAiOverview();
    });

    it("T24.4 AI 작업 중에도 정렬 단추는 빠른 서식처럼 켜져 있다", async () => {
      vi.mocked(jobs.edit).mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
      vi.mocked(projects.recordEdit).mockResolvedValue(META);
      const emit = (ev: jobs.EditEvent) => act(() => vi.mocked(jobs.edit).mock.lastCall![1](ev));
      const { bar, pick } = await setup();
      await pick("봄 시즌 세일");
      const aligns = () => within(group(bar)!).getAllByRole("button");
      await user.type(screen.getByLabelText("수정 요청"), "제목 바꿔 줘");
      const send = screen.getByRole("button", { name: "보내기" });
      await waitFor(() => expect(send).toBeEnabled());
      await user.click(send);
      await waitFor(() => expect(jobs.edit).toHaveBeenCalled());
      emit({ type: "started", jobId: "j1", provider: { id: "claude", name: "Claude" }, stepped: false });
      expect(within(bar).getByTestId("toExport")).toBeDisabled();
      expect(within(bar).getByRole("textbox", { name: "글자 크기" })).toBeEnabled();
      for (const b of aligns()) expect(b).toBeEnabled();
      emit({ type: "failed", error: { code: "E_TIMEOUT", message: "x", params: { provider: "Claude", sec: "180" } }, retryOther: null });
    });
  });
});
