import { useState, type ComponentProps } from "react";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Layouts } from "../../canvas";
import type { Design, Element, ProjectMeta } from "../../domain";
import { AppError, fonts, presets, projects } from "../../ipc";
import { format, formatError, setLanguage } from "../../ui/messages";
import { editorReducer, initEditor } from "./editorState";
import type { FieldValue } from "./fieldRules";
import { EditorScreen } from "./EditorScreen";
import { LayersList } from "./LayersList";
import { PropsPanel } from "./PropsPanel";

const DESIGN = basic as Design;
const byId = (id: string) => DESIGN.elements.find((e) => e.id === id) as Element;
const TITLE = byId("a1b2c3d4"); // 텍스트 "봄 시즌 세일", Pretendard 700, 96px
const PHOTO = byId("0f1e2d3c"); // 이미지
const RECT = byId("deadbeef");
const PATH = byId("fedcba98"); // d "M0 0 L100 0 L50 100 Z", 100×100

const FAMILIES: fonts.FontFamily[] = [
  { family: "Pretendard", weights: [400, 600, 700], source: "builtin", files: [] },
  { family: "Noto Sans KR", weights: [400, 900], source: "builtin", files: [] },
];
const user = userEvent.setup();

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  fonts: { list: vi.fn(), layout: vi.fn(), listPc: vi.fn(), copyPc: vi.fn(), upload: vi.fn(), remove: vi.fn() },
  projects: { open: vi.fn(), list: vi.fn(), saveDesign: vi.fn(), history: vi.fn() },
  presets: { list: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));
const copyPc = vi.mocked(fonts.copyPc);
const onFontsChanged = vi.fn(() => Promise.resolve());

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(fonts.listPc).mockResolvedValue([{ id: "b1", family: "Arial", weight: 400, hangul: false, variable: false }]);
});

/** 편집 화면처럼 PC 폰트 복사 잠금 한 벌을 쥔 속성 패널. */
function Panel(props: Omit<ComponentProps<typeof PropsPanel>, "lock">) {
  return <PropsPanel {...props} lock={useState(false)} />;
}

function renderPanel(element: Element | null, layouts: Layouts = {}) {
  const onChange = vi.fn<(v: FieldValue) => void>();
  render(<Panel element={element} families={FAMILIES} layouts={layouts} onChange={onChange} onFontsChanged={onFontsChanged} />);
  return onChange;
}

const box = (name: string) => screen.getByLabelText<HTMLInputElement>(name);
const NOTE = format("L_FIELD_AI_NOTE");
const fontBox = () => screen.getByRole("button", { name: "폰트" });
async function pickFont(row: string) {
  await user.click(fontBox());
  await user.click(await screen.findByRole("button", { name: row }));
}
const PC_ROW = format("L_FONT_ROW", { name: "Arial", weights: "400" });

async function retype(name: string, text: string) {
  await user.clear(box(name));
  if (text) await user.type(box(name), text);
  await user.tab();
}

describe("PropsPanel", () => {
  it("텍스트 요소의 8종 값을 보인다", () => {
    renderPanel(TITLE);
    expect(box("텍스트").value).toBe("봄 시즌 세일");
    expect(box("X").value).toBe("90");
    expect(box("Y").value).toBe("200");
    expect(box("너비").value).toBe("900");
    expect(box("높이").value).toBe("120");
    expect(box("색").value).toBe("#111111");
    expect(fontBox()).toHaveTextContent("Pretendard");
    expect(box("굵기").value).toBe("700");
    expect(box("글자 크기").value).toBe("96");
  });

  it("8종을 고치면 검사를 통과한 값으로 onChange", async () => {
    const onChange = renderPanel(TITLE);
    await retype("텍스트", "봄맞이 세일");
    await retype("X", "-16384");
    await retype("Y", "32768");
    await retype("너비", "1");
    await retype("높이", "32768");
    await retype("색", "#E60012");
    await retype("글자 크기", "2000");
    await user.selectOptions(box("굵기"), "400");
    await pickFont("Noto Sans KR");
    expect(onChange.mock.calls.map(([v]) => v)).toEqual([
      { field: "text", value: "봄맞이 세일" },
      { field: "x", value: -16384 },
      { field: "y", value: 32768 },
      { field: "w", value: 1 },
      { field: "h", value: 32768 },
      { field: "color", value: "#E60012" },
      { field: "size", value: 2000 },
      { field: "font", value: { family: "Pretendard", weight: 400 } },
      // 700 이 없는 패밀리 → 그 패밀리의 첫 굵기
      { field: "font", value: { family: "Noto Sans KR", weight: 400 } },
    ]);
  });

  it("Enter 로도 확정한다", async () => {
    const onChange = renderPanel(TITLE);
    await user.clear(box("X"));
    await user.type(box("X"), "12{Enter}");
    expect(onChange).toHaveBeenCalledWith({ field: "x", value: 12 });
  });

  it.each([
    ["너비", "0", "E_RANGE: 너비은(는) 1~32768 사이여야 합니다", "900"],
    ["높이", "32769", "E_RANGE: 높이은(는) 1~32768 사이여야 합니다", "120"],
    ["X", "-16385", "E_RANGE: X은(는) -16384~32768 사이여야 합니다", "90"],
    ["Y", "abc", "E_RANGE: Y은(는) -16384~32768 사이여야 합니다", "200"],
    ["글자 크기", "0", "E_RANGE: 글자 크기은(는) 1~2000 사이여야 합니다", "96"],
    ["색", "#12345", "E_FORMAT: 색 형식이 올바르지 않습니다 (#RRGGBB)", "#111111"],
  ])("%s 에 %s → 라벨 든 오류·이전 값", async (name, text, message, before) => {
    const onChange = renderPanel(TITLE);
    await retype(name, text);
    expect(screen.getByRole("alert")).toHaveTextContent(message);
    expect(box(name).value).toBe(before);
    expect(box(name)).toHaveAttribute("aria-invalid", "true");
    expect(onChange).not.toHaveBeenCalled();
    await retype(name, before === "#111111" ? "#222222" : "10");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("텍스트 501자 → E_RANGE·이전 값", async () => {
    const onChange = renderPanel(TITLE);
    await user.clear(box("텍스트"));
    await user.paste("가".repeat(501));
    await user.tab();
    expect(screen.getByRole("alert")).toHaveTextContent("E_RANGE: 텍스트은(는) 0~500 사이여야 합니다");
    expect(box("텍스트").value).toBe("봄 시즌 세일");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("굵기 목록 = 폰트 목록의 그 패밀리 굵기", async () => {
    renderPanel(TITLE);
    const opts = within(box("굵기")).getAllByRole("option").map((o) => o.textContent);
    expect(opts).toEqual(["400", "600", "700"]);
    await user.click(fontBox());
    const builtin = screen.getByRole("group", { name: format("L_FONT_GROUP_BUILTIN") });
    const fams = within(builtin).getAllByRole("button").map((o) => o.textContent);
    expect(fams).toEqual(["Pretendard", "Noto Sans KR"]);
  });

  it("목록에 없는 굵기는 (없음) 으로 남긴다", () => {
    renderPanel({ ...TITLE, font: { family: "Noto Sans KR", weight: 700 } } as Element);
    const opts = within(box("굵기")).getAllByRole("option").map((o) => o.textContent);
    expect(opts).toEqual(["700 (없음)", "400", "900"]);
  });

  it("대체 폰트 쓰인 텍스트 요소엔 표식", () => {
    const layout = { lines: [], contentHeight: 0, fallback: true };
    renderPanel(TITLE, { [TITLE.id]: layout });
    expect(screen.getByText("대체 폰트")).toBeInTheDocument();
  });

  it("대체 폰트 없으면 표식 없음", () => {
    renderPanel(TITLE, { [TITLE.id]: { lines: [], contentHeight: 0, fallback: false } });
    expect(screen.queryByText("대체 폰트")).toBeNull();
  });

  it("이미지 선택 때만 설명 칸, 300자 통과·301자 거부", async () => {
    const onChange = renderPanel(PHOTO);
    expect(screen.queryByLabelText("텍스트")).toBeNull();
    expect(screen.queryByLabelText("색")).toBeNull();
    await user.click(box(NOTE));
    await user.paste("나".repeat(301));
    await user.tab();
    expect(screen.getByRole("alert")).toHaveTextContent(`E_RANGE: ${NOTE}은(는) 0~300 사이여야 합니다`);
    expect(box(NOTE).value).toBe("");
    expect(onChange).not.toHaveBeenCalled();
    await user.click(box(NOTE));
    await user.paste("나".repeat(300));
    await user.tab();
    expect(onChange).toHaveBeenCalledWith({ field: "aiNote", value: "나".repeat(300) });
  });

  it("텍스트·도형엔 설명 칸 없음", () => {
    renderPanel(TITLE);
    expect(screen.queryByLabelText(NOTE)).toBeNull();
  });

  it("도형 색은 fill, 빈 칸 = 채움 없음", async () => {
    const onChange = renderPanel(RECT);
    expect(box("색").value).toBe("#E60012");
    expect(screen.queryByLabelText(NOTE)).toBeNull();
    await retype("색", "");
    expect(onChange).toHaveBeenCalledWith({ field: "color", value: null });
  });

  it("path W·H 를 경로보다 작게 → onChange 값, 적용해도 d 그대로", async () => {
    const onChange = renderPanel(PATH);
    await retype("너비", "10");
    await retype("높이", "5");
    const state = onChange.mock.calls.reduce(
      (s, [value]) => editorReducer(s, { type: "setProp", id: PATH.id, value }),
      initEditor(DESIGN),
    );
    const after = state.design.elements.find((e) => e.id === PATH.id);
    expect(after).toMatchObject({ w: 10, h: 5, d: "M0 0 L100 0 L50 100 Z" });
  });

  it("선택 없음 → 안내 문구", () => {
    renderPanel(null);
    expect(screen.getByText("고칠 요소를 선택해 주세요.")).toBeInTheDocument();
  });
});

describe("폰트 칸 — 요소에 적용할 때 PC 폰트 복사 (T20.3)", () => {
  it("PC 줄 → copyPc 한 번, 복사 결과로 적용하고 폰트 목록을 다시 읽는다", async () => {
    copyPc.mockResolvedValue({ family: "Arial MT", weight: 400 });
    const onChange = renderPanel(TITLE);
    await pickFont(PC_ROW);
    await waitFor(() => expect(onFontsChanged).toHaveBeenCalledOnce());
    expect(copyPc).toHaveBeenCalledExactlyOnceWith("b1");
    expect(onChange).toHaveBeenCalledExactlyOnceWith({ field: "font", value: { family: "Arial MT", weight: 400 } });
  });

  it("목록 다시 읽기가 끝난 뒤에 적용하고, 그때까지 칸을 잠근다", async () => {
    copyPc.mockResolvedValue({ family: "Arial MT", weight: 400 });
    let reloaded!: () => void;
    onFontsChanged.mockReturnValueOnce(new Promise<void>((r) => (reloaded = r)));
    const onChange = renderPanel(TITLE);
    await pickFont(PC_ROW);
    await waitFor(() => expect(onFontsChanged).toHaveBeenCalledOnce());
    expect(onChange).not.toHaveBeenCalled();
    expect(box("굵기")).toBeDisabled();
    reloaded();
    await waitFor(() => expect(onChange).toHaveBeenCalledExactlyOnceWith({ field: "font", value: { family: "Arial MT", weight: 400 } }));
    await waitFor(() => expect(box("굵기")).toBeEnabled());
  });

  it("목록 다시 읽기가 실패해도 복사한 값으로 한 번 적용한다", async () => {
    copyPc.mockResolvedValue({ family: "Arial MT", weight: 400 });
    onFontsChanged.mockRejectedValueOnce(new AppError("E_IO", "io", {}));
    const onChange = renderPanel(TITLE);
    await pickFont(PC_ROW);
    await waitFor(() => expect(onChange).toHaveBeenCalledExactlyOnceWith({ field: "font", value: { family: "Arial MT", weight: 400 } }));
    await waitFor(() => expect(box("굵기")).toBeEnabled());
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("내장 줄 → 복사 없이 바로 적용", async () => {
    const onChange = renderPanel(TITLE);
    await pickFont("Noto Sans KR");
    expect(onChange).toHaveBeenCalledExactlyOnceWith({ field: "font", value: { family: "Noto Sans KR", weight: 400 } });
    expect(copyPc).not.toHaveBeenCalled();
    expect(onFontsChanged).not.toHaveBeenCalled();
  });

  it("복사 실패 → 요소 그대로, 오류는 hex id 대신 패밀리 이름", async () => {
    copyPc.mockRejectedValue(new AppError("E_FILE_BROKEN", "broken", { file: "b1" }));
    const onChange = renderPanel(TITLE);
    await pickFont(PC_ROW);
    expect(await screen.findByRole("alert")).toHaveTextContent(formatError({ code: "E_FILE_BROKEN", params: { file: "Arial" } }));
    expect(onChange).not.toHaveBeenCalled();
    expect(onFontsChanged).not.toHaveBeenCalled();
  });

  it("복사 중에는 폰트·굵기·크기 칸을 잠그고, 끝나면 풀리며 포커스는 폰트 칸 단추에 남는다", async () => {
    let resolve!: (v: fonts.PcCopy) => void;
    copyPc.mockReturnValue(new Promise((r) => (resolve = r)));
    renderPanel(TITLE);
    await pickFont(PC_ROW);
    expect(fontBox()).toHaveAttribute("aria-disabled", "true");
    expect(fontBox()).toHaveFocus();
    expect(box("굵기")).toBeDisabled();
    expect(box("글자 크기")).toBeDisabled();
    await user.click(fontBox());
    expect(screen.queryByRole("dialog")).toBeNull();
    resolve({ family: "Arial", weight: 400 });
    await waitFor(() => expect(box("굵기")).toBeEnabled());
    expect(fontBox()).not.toHaveAttribute("aria-disabled");
    expect(fontBox()).toHaveFocus();
  });

  it("복사 중 다른 요소를 골라도 복사 결과는 처음 요소에만 적용된다", async () => {
    let resolve!: (v: fonts.PcCopy) => void;
    copyPc.mockReturnValue(new Promise((r) => (resolve = r)));
    const first = vi.fn<(v: FieldValue) => void>();
    const second = vi.fn<(v: FieldValue) => void>();
    const props = { families: FAMILIES, layouts: {}, onFontsChanged };
    const { rerender } = render(<Panel element={TITLE} onChange={first} {...props} />);
    await pickFont(PC_ROW);
    rerender(<Panel element={byId("c0ffee01")} onChange={second} {...props} />);
    resolve({ family: "Arial", weight: 400 });
    await waitFor(() => expect(first).toHaveBeenCalledExactlyOnceWith({ field: "font", value: { family: "Arial", weight: 400 } }));
    expect(second).not.toHaveBeenCalled();
  });
});

describe("이미지 설명 칸 (T29.1·T29.2)", () => {
  const help = () => format("I_FIELD_AI_NOTE_HELP");

  it.each(["ko", "en"] as const)("%s: 이름·자리표시·보조 글", (lang) => {
    setLanguage(lang);
    renderPanel(PHOTO);
    const note = box(format("L_FIELD_AI_NOTE"));
    expect(note).toHaveAttribute("placeholder", format("L_FIELD_AI_NOTE_HINT"));
    expect(screen.getByText(help())).toBeInTheDocument();
  });

  it("보조 글이 칸 설명으로 읽히고, 오류가 나면 오류와 함께", async () => {
    renderPanel(PHOTO);
    expect(box(NOTE)).toHaveAccessibleDescription(help());
    await user.click(box(NOTE));
    await user.paste("나".repeat(301));
    await user.tab();
    const alert = screen.getByRole("alert");
    expect(box(NOTE)).toHaveAccessibleDescription(`${help()} ${alert.textContent}`);
  });
});

describe("편집 패널 모양 (T21.2)", () => {
  const groups = () => screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent);

  it("요소 목록 머리 = 요소 + n개", () => {
    render(<LayersList elements={DESIGN.elements} selected={null} onSelect={vi.fn()} />);
    const head = screen.getByRole("heading", { level: 2, name: "요소" });
    expect(head.nextElementSibling).toHaveTextContent(new RegExp(`^${DESIGN.elements.length}개$`));
  });

  it("편집 패널 이름 = 편집 (보이는 머리 없음)", async () => {
    vi.stubGlobal("ResizeObserver", class { observe = vi.fn(); disconnect = vi.fn(); });
    onTestFinished(() => {
      vi.unstubAllGlobals();
    });
    const meta = { v: 1, id: "a".repeat(16), name: "봄 세일", presetSourceId: "p1", preset: { safeMargin: {} } } as ProjectMeta;
    vi.mocked(projects.open).mockResolvedValue({ meta, design: DESIGN });
    vi.mocked(projects.history).mockResolvedValue({ chat: [], canUndo: false });
    vi.mocked(presets.list).mockResolvedValue([]);
    vi.mocked(fonts.list).mockResolvedValue([]);
    vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
    render(<EditorScreen title="편집기" projectId={meta.id} navigate={vi.fn()} />);
    expect(await screen.findByRole("complementary", { name: "편집" })).toBeInTheDocument();
  });

  it("텍스트 요소: 묶음 텍스트 → 위치·크기 → 글자 → 색", () => {
    renderPanel(TITLE);
    expect(groups()).toEqual(["텍스트", "위치·크기", "글자", "색"]);
  });

  it.each([
    ["도형", RECT, ["위치·크기", "색"]],
    ["이미지", PHOTO, ["위치·크기", NOTE]],
  ])("%s 요소엔 글자 묶음 없음", (_, el, want) => {
    renderPanel(el);
    expect(groups()).toEqual(want);
    expect(screen.queryByRole("button", { name: "폰트" })).toBeNull();
  });
});

describe("LayersList", () => {
  it("배열 역순으로 보이고 누르면 선택", async () => {
    const onSelect = vi.fn();
    render(<LayersList elements={DESIGN.elements} selected={TITLE.id} onSelect={onSelect} />);
    const names = screen.getAllByRole("button").map((b) => b.textContent);
    expect(names).toEqual(["도형", "도형", "도형", "도형", "29,900원", "봄 시즌 세일", "이미지", "이미지"]);
    expect(screen.getByRole("button", { name: "봄 시즌 세일" })).toHaveAttribute("aria-pressed", "true");
    await user.click(screen.getByRole("button", { name: "29,900원" }));
    expect(onSelect).toHaveBeenCalledWith("c0ffee01");
  });

  it("요소 없음 → 안내 문구", () => {
    render(<LayersList elements={[]} selected={null} onSelect={vi.fn()} />);
    expect(screen.getByText("요소가 없습니다.")).toBeInTheDocument();
  });
});
