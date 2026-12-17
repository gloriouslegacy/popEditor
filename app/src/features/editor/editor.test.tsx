import { beforeAll, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { fonts, log, presets, projects, templates, type Opened } from "../../ipc";
import { format, setLanguage } from "../../ui/messages";
import { EditorScreen } from "./index";
import { templateNameError } from "./SaveTemplateDialog";
import { MAX_WAIT_MS, RETRY_MS } from "./useAutosave";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { open: vi.fn(), list: vi.fn(), reapply: vi.fn(), saveDesign: vi.fn(), history: vi.fn() },
  presets: { list: vi.fn(), get: vi.fn() },
  templates: { save: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn(), listPc: vi.fn(), copyPc: vi.fn(), remove: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const ID = "aaaaaaaaaaaaaaaa";
const DESIGN = basic as Design;
const PRESET = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, safeMargin: { top: 50, bottom: 50, left: 50, right: 50 } } as Preset;
const META = { v: 1, id: ID, name: "가을 정기세일", presetSourceId: "p1", preset: PRESET } as ProjectMeta;
const OPENED: Opened = { meta: META, design: DESIGN };
const SUMMARY: presets.PresetSummary[] = [{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }];
const appErr = (code: string, params: Record<string, string> = {}) => ({ code, message: `x ${code}`, params });
const user = userEvent.setup();

const openMock = vi.mocked(projects.open);
const reapplyMock = vi.mocked(projects.reapply);
const saveMock = vi.mocked(templates.save);

const renderEditor = () => render(<EditorScreen title="편집" projectId={ID} navigate={vi.fn()} />);
const loaded = () => screen.findByRole("heading", { name: "가을 정기세일" });

beforeAll(() => {
  // jsdom 에 ResizeObserver 가 없다(알림 없음 → 배율은 처음 값 1).
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

beforeEach(() => {
  vi.clearAllMocks();
  openMock.mockResolvedValue(OPENED);
  vi.mocked(projects.saveDesign).mockResolvedValue(META);
  vi.mocked(projects.history).mockResolvedValue({ chat: [], canUndo: false });
  vi.mocked(projects.list).mockResolvedValue([{ id: ID, meta: META }]);
  vi.mocked(presets.list).mockResolvedValue(SUMMARY);
  vi.mocked(presets.get).mockResolvedValue({ ...PRESET, w: 1920, h: 1080 });
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
});

describe("열기·보기", () => {
  it("projects.open 으로 읽어 이름·프리셋·크기와 시안(읽기 전용)을 보인다", async () => {
    renderEditor();
    expect(await loaded()).toBeInTheDocument();
    expect(openMock).toHaveBeenCalledExactlyOnceWith(ID);
    expect(screen.getByText("본관 1F 세로 DID, 1080×1920")).toBeInTheDocument();
    const canvas = screen.getByTestId("canvas");
    expect(await within(canvas).findByRole("img", { name: "가을 정기세일" })).toHaveAttribute("viewBox", "0 0 1080 1920");
    expect(within(canvas).queryByRole("textbox")).not.toBeInTheDocument();
  });

  it("손상(E_FILE_BROKEN)이면 파일 자리에 프로젝트 이름, 내부 경로는 보이지 않는다", async () => {
    openMock.mockRejectedValue(appErr("E_FILE_BROKEN", { file: `projects/${ID}/design.json` }));
    renderEditor();
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("E_FILE_BROKEN: 가을 정기세일: 파일을 읽을 수 없습니다");
    expect(alert).not.toHaveTextContent("design.json");
    expect(screen.queryByTestId("canvas")).not.toBeInTheDocument();
  });

  it("없는 id(null)도 E_FILE_BROKEN, 목록에 이름이 없으면 '이 프로젝트'", async () => {
    openMock.mockResolvedValue(null);
    vi.mocked(projects.list).mockResolvedValue([]);
    renderEditor();
    expect(await screen.findByRole("alert")).toHaveTextContent("E_FILE_BROKEN: 이 프로젝트: 파일을 읽을 수 없습니다");
    expect(log.warn).toHaveBeenCalledWith("editor projects_open E_FILE_BROKEN missing=true");
  });

  it("그 밖의 열기 실패는 받은 코드 그대로", async () => {
    openMock.mockRejectedValue(appErr("E_FILE_READ", { file: "x" }));
    renderEditor();
    expect(await screen.findByRole("alert")).toHaveTextContent("E_FILE_READ");
  });
});

describe("T10.6 최신 프리셋 다시 적용(화면)", () => {
  it("확인창 → presets.get 의 최신 값으로 projects.reapply, 새 시안과 알림을 보인다", async () => {
    const after: Opened = { meta: { ...META, preset: { ...PRESET, w: 1920, h: 1080 } }, design: { ...DESIGN, canvas: { ...DESIGN.canvas, w: 1920, h: 1080 } } };
    reapplyMock.mockResolvedValue(after);
    renderEditor();
    await loaded();
    const btn = screen.getByRole("button", { name: "최신 프리셋 다시 적용" });
    await waitFor(() => expect(btn).toBeEnabled());
    await user.click(btn);
    const dlg = screen.getByTestId("reapplyDlg");
    expect(dlg).toHaveTextContent("프리셋 '본관 1F 세로 DID'의 최신 값을 이 프로젝트에 적용합니다.");
    expect(reapplyMock).not.toHaveBeenCalled();
    await user.click(within(dlg).getByRole("button", { name: "적용" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("최신 프리셋 값을 적용했습니다."));
    expect(presets.get).toHaveBeenCalledWith("p1");
    expect(reapplyMock).toHaveBeenCalledExactlyOnceWith(ID, { ...PRESET, w: 1920, h: 1080 });
    expect(screen.getByText("본관 1F 세로 DID, 1920×1080")).toBeInTheDocument();
    expect(screen.queryByTestId("reapplyDlg")).not.toBeInTheDocument();
  });

  it("취소하면 적용하지 않는다", async () => {
    renderEditor();
    await loaded();
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeEnabled());
    await user.click(screen.getByTestId("reapplyPreset"));
    await user.click(screen.getByRole("button", { name: "취소" }));
    expect(screen.queryByTestId("reapplyDlg")).not.toBeInTheDocument();
    expect(reapplyMock).not.toHaveBeenCalled();
  });

  it("원래 프리셋이 지워졌으면 버튼 비활성과 이유", async () => {
    vi.mocked(presets.list).mockResolvedValue([]);
    renderEditor();
    await loaded();
    const hint = await screen.findByText("원래 프리셋이 삭제되어 다시 적용할 수 없습니다.");
    const btn = screen.getByTestId("reapplyPreset");
    expect(btn).toBeDisabled();
    expect(btn).toHaveAttribute("aria-describedby", hint.id);
  });

  it("확인 사이 프리셋이 지워졌으면(get null) 적용하지 않고 비활성", async () => {
    vi.mocked(presets.get).mockResolvedValue(null);
    renderEditor();
    await loaded();
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeEnabled());
    await user.click(screen.getByTestId("reapplyPreset"));
    await user.click(screen.getByRole("button", { name: "적용" }));
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeDisabled());
    expect(reapplyMock).not.toHaveBeenCalled();
  });

  it("적용 실패는 확인창 안 적용 버튼 근처에, 창은 그대로", async () => {
    reapplyMock.mockRejectedValue(appErr("E_SAVE", { path: "design.json" }));
    renderEditor();
    await loaded();
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeEnabled());
    await user.click(screen.getByTestId("reapplyPreset"));
    await user.click(screen.getByRole("button", { name: "적용" }));
    expect(await within(screen.getByTestId("reapplyDlg")).findByRole("alert")).toHaveTextContent("E_SAVE");
    expect(screen.getByRole("button", { name: "적용" })).toBeEnabled();
  });
});

describe("T4.2 내 템플릿 저장(화면)", () => {
  const openDialog = async () => {
    renderEditor();
    await loaded();
    await user.click(screen.getByRole("button", { name: "내 템플릿으로 저장" }));
    return screen.getByTestId("saveTplDlg");
  };

  it("이름(앞뒤 공백 제거)과 지금 시안으로 templates.save, 저장 알림", async () => {
    saveMock.mockResolvedValue({ id: "t1", name: "봄세일 세로 v2", orientation: "portrait", builtin: false, design: DESIGN });
    const dlg = await openDialog();
    await user.type(within(dlg).getByLabelText("템플릿 이름"), "  봄세일 세로 v2 ");
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("'봄세일 세로 v2' 템플릿을 저장했습니다."));
    expect(saveMock).toHaveBeenCalledExactlyOnceWith("봄세일 세로 v2", DESIGN, "ko");
    expect(screen.queryByTestId("saveTplDlg")).not.toBeInTheDocument();
  });

  it("T14.10 저장 시점의 화면 언어를 넘긴다", async () => {
    saveMock.mockResolvedValue({ id: "t1", name: "a", orientation: "portrait", builtin: false, design: DESIGN });
    const dlg = await openDialog();
    await user.type(within(dlg).getByLabelText("템플릿 이름"), "a");
    const submit = within(dlg).getByRole("button", { name: "저장" });
    act(() => setLanguage("en"));
    await user.click(submit);
    await waitFor(() => expect(saveMock).toHaveBeenCalledExactlyOnceWith("a", DESIGN, "en"));
  });

  it("빈 이름은 E_REQUIRED, 41자는 E_RANGE — 저장하지 않고 칸 옆에, 값은 그대로", async () => {
    const dlg = await openDialog();
    const input = within(dlg).getByLabelText("템플릿 이름");
    await user.type(input, "   ");
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    expect(within(dlg).getByRole("alert")).toHaveTextContent("E_REQUIRED: 템플릿 이름을(를) 입력하세요");
    await user.clear(input);
    await user.type(input, "가".repeat(41));
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    expect(within(dlg).getByRole("alert")).toHaveTextContent("E_RANGE: 템플릿 이름은(는) 1~40 사이여야 합니다");
    expect(input).toHaveValue("가".repeat(41));
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(saveMock).not.toHaveBeenCalled();
  });

  it("백엔드 E_DUP_NAME 은 칸 옆, E_SAVE 는 저장 버튼 근처 — 넣은 값 유지", async () => {
    saveMock.mockRejectedValueOnce(appErr("E_DUP_NAME", { field: "name" })).mockRejectedValueOnce(appErr("E_SAVE", { path: "t.json" }));
    const dlg = await openDialog();
    const input = within(dlg).getByLabelText("템플릿 이름");
    await user.type(input, "세일 세로");
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    const dup = await within(dlg).findByRole("alert");
    expect(dup).toHaveTextContent("E_DUP_NAME: 같은 이름이 이미 있습니다");
    expect(input.getAttribute("aria-describedby")).toContain(dup.id);
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    await waitFor(() => expect(within(dlg).getByRole("alert")).toHaveTextContent("E_SAVE"));
    expect(input).toHaveValue("세일 세로");
    expect(input).not.toHaveAttribute("aria-invalid");
  });

  it("templateNameError: 40자까지 통과", () => {
    expect(templateNameError(" " + "가".repeat(40) + " ")).toBeNull();
    expect(templateNameError("가".repeat(41))?.code).toBe("E_RANGE");
  });
});

describe("F8 편집기 조립(T8.1·T8.4·T8.6 저장·T10.1)", () => {
  const box = (name: string) => screen.getByLabelText<HTMLInputElement>(name);
  const layers = () => screen.getByRole("heading", { name: "요소" }).parentElement!;
  const pickLayer = (name: string, nth = 0) => user.click(within(layers()).getAllByRole("button", { name })[nth]);
  const retype = async (name: string, value: string) => {
    await user.clear(box(name));
    await user.type(box(name), value);
    await user.tab();
  };
  const lastSaved = () => vi.mocked(projects.saveDesign).mock.lastCall;

  it("속성 편집 → 캔버스 반영 → 1초 안에 saveDesign 에 같은 값(aiNote 포함)", async () => {
    renderEditor();
    await loaded();
    await pickLayer("봄 시즌 세일");
    await retype("텍스트", "봄맞이 세일");
    await retype("X", "120");
    await pickLayer("이미지", 1);
    await retype(format("L_FIELD_AI_NOTE"), "매장 정면 사진");
    const t0 = Date.now();
    const hit = within(screen.getByTestId("canvas")).getByRole("button", { name: "봄맞이 세일" });
    expect(hit.style.left).toBe("120px");
    const expected = structuredClone(DESIGN);
    Object.assign(expected.elements[2], { text: "봄맞이 세일", x: 120 });
    Object.assign(expected.elements[0], { aiNote: "매장 정면 사진" });
    await waitFor(() => expect(lastSaved()).toEqual([ID, expected]), { timeout: 1000 });
    expect(Date.now() - t0).toBeLessThan(1000);
  });

  it("텍스트가 상자를 넘치면 h 를 내용 높이로 늘려 저장", async () => {
    vi.mocked(fonts.layout).mockImplementation(async (texts) =>
      texts.map((t) => ({ lines: [], contentHeight: t.content.includes("\n") ? 250.4 : 0, fallback: false })),
    );
    renderEditor();
    await loaded();
    await pickLayer("봄 시즌 세일");
    await retype("텍스트", "봄{Enter}넘치는 세일");
    await waitFor(() => expect(box("높이")).toHaveValue("251"));
    await waitFor(() => expect(lastSaved()?.[1].elements[2]).toMatchObject({ text: "봄\n넘치는 세일", h: 251 }));
  });

  it("열기만으로는 저장하지 않는다", async () => {
    renderEditor();
    await loaded();
    await new Promise((r) => setTimeout(r, MAX_WAIT_MS + 100));
    expect(projects.saveDesign).not.toHaveBeenCalled();
  });

  it("레이어를 누르면 속성 패널이 그 요소, 캔버스에 선택 테두리", async () => {
    renderEditor();
    await loaded();
    expect(screen.getByText("고칠 요소를 선택해 주세요.")).toBeInTheDocument();
    await pickLayer("29,900원");
    expect(box("텍스트")).toHaveValue("29,900원");
    expect(box("X")).toHaveValue("-20");
    expect(within(layers()).getByRole("button", { name: "29,900원" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId("selection")).toBeInTheDocument();
  });

  it("배경은 캔버스 누르기 자리가 없고 레이어 목록으로 선택한다", async () => {
    const bg = { id: "bg000001", kind: "shape", role: "background", geom: "rect", x: 0, y: 0, w: 1080, h: 1920, rotation: 0, fill: "#EEEEEE", stroke: null, radius: 0 };
    openMock.mockResolvedValue({ meta: META, design: { ...DESIGN, elements: [bg, DESIGN.elements[2]] } as Design });
    renderEditor();
    await loaded();
    expect(within(screen.getByTestId("canvas")).queryByRole("button", { name: "도형" })).not.toBeInTheDocument();
    await pickLayer("도형");
    expect(box("너비")).toHaveValue("1080");
    expect(box("색")).toHaveValue("#EEEEEE");
    expect(screen.getByTestId("selection")).toBeInTheDocument();
  });

  it("T20.3 PC 폰트 복사 → 목록을 다시 읽어 캔버스가 새 패밀리로 글자를 그린다(레이아웃 오류 없음)", async () => {
    const added: string[] = [];
    onTestFinished(() => void vi.unstubAllGlobals());
    vi.stubGlobal(
      "FontFace",
      class {
        constructor(public family: string) {}
        load() {
          return Promise.resolve(this);
        }
      },
    );
    Object.defineProperty(document, "fonts", { value: { add: (f: { family: string }) => added.push(f.family) }, configurable: true });
    const builtin: fonts.FontFamily = {
      family: "Pretendard",
      weights: [400, 700],
      source: "builtin",
      files: [400, 700].map((weight) => ({ weight, asset: `builtin-fonts/Pretendard-${weight}.otf` })),
    };
    const copied: fonts.FontFamily = { family: "Arial MT", weights: [400], source: "upload", files: [{ weight: 400, asset: `fonts/${"b".repeat(64)}.ttf` }] };
    // 다시 읽기를 레이아웃보다 늦게 끝내 적용 순서를 드러낸다(실제 ipc 와 같은 순서).
    const relisted = () => new Promise<fonts.FontFamily[]>((r) => setTimeout(() => r([builtin, copied]), 50));
    vi.mocked(fonts.list).mockResolvedValueOnce([builtin]).mockImplementation(relisted);
    vi.mocked(fonts.layout).mockImplementation(async (texts) =>
      texts.map(({ content, family, weight }) => {
        const range = { start: 0, end: new TextEncoder().encode(content).length };
        const run = { font: { family, weight }, textRange: range, width: 10, glyphs: [] };
        return { lines: [{ textRange: range, x: 0, baselineY: 20, width: 10, runs: [run] }], contentHeight: 0, fallback: false };
      }),
    );
    vi.mocked(fonts.listPc).mockResolvedValue([{ id: "b1", family: "Arial", weight: 400, hangul: false, variable: false }]);
    vi.mocked(fonts.copyPc).mockResolvedValue({ family: "Arial MT", weight: 400 });
    const tspan = () => within(screen.getByTestId("canvas")).getByText("봄 시즌 세일", { selector: "tspan" });
    renderEditor();
    await loaded();
    await waitFor(() => expect(tspan()).toHaveAttribute("font-family", '"Pretendard"'));
    await pickLayer("봄 시즌 세일");
    await user.click(within(screen.getByRole("complementary", { name: "편집" })).getByRole("button", { name: "폰트" }));
    await user.click(await screen.findByRole("button", { name: format("L_FONT_ROW", { name: "Arial", weights: "400" }) }));
    await waitFor(() => expect(fonts.copyPc).toHaveBeenCalledExactlyOnceWith("b1"));
    await waitFor(() => expect(tspan()).toHaveAttribute("font-family", '"Arial MT"'));
    expect(added).toContain("Arial MT");
    expect(log.warn).not.toHaveBeenCalledWith("editor canvas E_FONT_LOAD");
  });

  it("T20.3 다시 읽기가 겹쳐 첫 응답이 늦게 와도 속성 패널 목록과 캔버스가 둘 다 두 번째 목록", async () => {
    const builtin: fonts.FontFamily = { family: "Pretendard", weights: [700], source: "builtin", files: [{ weight: 700, asset: "builtin-fonts/Pretendard-700.otf" }] };
    const mine = (weights: number[]): fonts.FontFamily => ({ family: "Mine", weights, source: "upload", files: weights.map((weight) => ({ weight, asset: `fonts/m${weight}.ttf` })) });
    let late!: (list: fonts.FontFamily[]) => void;
    vi.mocked(fonts.list)
      .mockResolvedValueOnce([builtin, mine([400, 700])])
      .mockReturnValueOnce(new Promise((r) => (late = r)))
      .mockResolvedValueOnce([builtin]);
    vi.mocked(fonts.remove).mockResolvedValue(null);
    vi.mocked(fonts.listPc).mockResolvedValue([]);
    const removeBtn = (weight: number) => screen.queryByRole("button", { name: format("L_REMOVE_ITEM", { name: `Mine ${weight}` }) });
    const remove = async (weight: number) => {
      await waitFor(() => expect(removeBtn(weight)).toBeEnabled());
      await user.click(removeBtn(weight)!);
      await user.click(screen.getByRole("button", { name: format("L_REMOVE") }));
    };
    renderEditor();
    await loaded();
    await pickLayer("봄 시즌 세일");
    await user.click(within(screen.getByRole("complementary", { name: "편집" })).getByRole("button", { name: "폰트" }));
    await remove(400);
    const firstCalls = vi.mocked(fonts.layout).mock.calls.length;
    await remove(700);
    await waitFor(() => expect(removeBtn(700)).not.toBeInTheDocument());
    // 폰트 버전이 바뀌면 캔버스가 레이아웃을 다시 받는다 — 두 번째 목록에서 한 번, 옛 목록이면 또 한 번.
    await waitFor(() => expect(vi.mocked(fonts.layout).mock.calls.length).toBeGreaterThan(firstCalls));
    const layoutCalls = vi.mocked(fonts.layout).mock.calls.length;
    await act(async () => late([builtin, mine([700])]));
    expect(removeBtn(700)).not.toBeInTheDocument();
    expect(fonts.list).toHaveBeenCalledTimes(3);
    expect(fonts.layout).toHaveBeenCalledTimes(layoutCalls);
  });
});

describe("F10 재적용·프로젝트 바뀜과 자동 저장", () => {
  const saves = () => vi.mocked(projects.saveDesign).mock;
  const editText = async (u = user) => {
    const layers = screen.getByRole("heading", { name: "요소" }).parentElement!;
    await u.click(within(layers).getByRole("button", { name: "봄 시즌 세일" }));
    await u.clear(screen.getByLabelText("텍스트"));
    await u.type(screen.getByLabelText("텍스트"), "봄맞이 세일");
    await u.tab();
  };
  const reapply = async (u = user) => {
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeEnabled());
    await u.click(screen.getByTestId("reapplyPreset"));
    await u.click(screen.getByRole("button", { name: "적용" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("최신 프리셋 값을 적용했습니다."));
  };

  beforeEach(() => {
    reapplyMock.mockResolvedValue({ meta: META, design: structuredClone(DESIGN) });
  });

  it("편집 직후(저장 대기 중) 재적용하면 그 뒤 옛 편집본을 저장하지 않는다", async () => {
    renderEditor();
    await loaded();
    await editText();
    await reapply();
    await new Promise((r) => setTimeout(r, MAX_WAIT_MS + 100));
    const at = reapplyMock.mock.invocationCallOrder[0];
    expect(saves().invocationCallOrder.filter((o) => o > at)).toEqual([]);
  });

  it("저장 실패(E_SAVE) 뒤 재적용하면 30초 재시도가 재적용 결과를 덮지 않는다", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const u = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
      vi.mocked(projects.saveDesign).mockRejectedValueOnce(appErr("E_SAVE", { path: "design.json" }));
      renderEditor();
      await loaded();
      await editText(u);
      await waitFor(() => expect(projects.saveDesign).toHaveBeenCalledTimes(1));
      await reapply(u);
      await vi.advanceTimersByTimeAsync(RETRY_MS + MAX_WAIT_MS);
      expect(projects.saveDesign).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("프로젝트가 바뀌면 옛 시안을 내리고, 옛 편집본은 이전 id 로만 저장한다", async () => {
    const ID2 = "bbbbbbbbbbbbbbbb";
    let resolve2!: (o: Opened) => void;
    openMock.mockImplementation((id) => (id === ID ? Promise.resolve(OPENED) : new Promise((r) => (resolve2 = r))));
    const { rerender } = renderEditor();
    await loaded();
    await editText();
    rerender(<EditorScreen title="편집" projectId={ID2} navigate={vi.fn()} />);
    expect(screen.queryByRole("heading", { name: "가을 정기세일" })).not.toBeInTheDocument();
    expect(screen.queryByLabelText("텍스트")).not.toBeInTheDocument();
    resolve2({ meta: { ...META, id: ID2, name: "겨울 세일" }, design: DESIGN });
    expect(await screen.findByRole("heading", { name: "겨울 세일" })).toBeInTheDocument();
    await new Promise((r) => setTimeout(r, MAX_WAIT_MS + 100));
    expect(saves().calls.map(([id]) => id)).toEqual([ID]);
  });
});
