import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { fonts } from "../../ipc";
import { format } from "../../ui/messages";
import { FontPicker } from "./index";
import { popPlace } from "./popPlace";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  fonts: { list: vi.fn(), listPc: vi.fn(), copyPc: vi.fn(), upload: vi.fn(), remove: vi.fn() },
}));

const listPc = vi.mocked(fonts.listPc);

const FAMILIES: fonts.FontFamily[] = [
  { family: "Pretendard", weights: [400, 700], source: "builtin", files: [] },
  { family: "Noto Sans KR", weights: [400, 700], source: "builtin", files: [] },
  { family: "BrandSans", weights: [300, 800], source: "upload", files: [] },
];
const pcFont = (id: string, family: string, weight: number, hangul: boolean): fonts.PcFont => ({ id, family, weight, hangul, variable: false });
const PC = [pcFont("a1", "Malgun Gothic", 400, true), pcFont("a2", "Malgun Gothic", 700, true), pcFont("b1", "Arial", 400, false)];

const renderPicker = (onChange = vi.fn(), onFontsChanged = vi.fn()) => {
  render(<FontPicker label="title font" value={{ family: "Pretendard", weight: 700 }} families={FAMILIES} onChange={onChange} onFontsChanged={onFontsChanged} />);
  return onChange;
};
const trigger = () => screen.getByRole("button", { name: "title font" });
const openPicker = async () => {
  await userEvent.click(trigger());
  return screen.getByRole("dialog", { name: format("L_FONT_PICK") });
};
const group = (key: string) => screen.queryByRole("group", { name: format(key) });
const rowNames = (key: string) => within(group(key)!).queryAllByRole("button").filter((b) => b.hasAttribute("data-opt")).map((b) => b.textContent);
const pcRow = (family: string, weight: number) => format("L_FONT_ROW", { name: family, weights: String(weight) });
const deferred = <T,>() => {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
};

beforeEach(() => {
  vi.clearAllMocks();
  listPc.mockResolvedValue(PC);
});

describe("FontPicker 묶음·라이선스 줄 (T20.6)", () => {
  it("내장 → 내 폰트 → PC 폰트 순서, PC 줄은 받은 순서 그대로·한글 표지", async () => {
    renderPicker();
    await openPicker();
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).not.toBeNull());
    const titles = screen.getAllByRole("group").map((g) => document.getElementById(g.getAttribute("aria-labelledby")!)?.textContent);
    expect(titles).toEqual([format("L_FONT_GROUP_BUILTIN"), format("L_FONT_GROUP_MINE"), format("L_FONT_GROUP_PC")]);
    expect(rowNames("L_FONT_GROUP_BUILTIN")).toEqual(["Pretendard", "Noto Sans KR"]);
    expect(rowNames("L_FONT_GROUP_MINE")).toEqual(["BrandSans"]);
    const hangul = format("L_FONT_TAG_HANGUL");
    expect(rowNames("L_FONT_GROUP_PC")).toEqual([pcRow("Malgun Gothic", 400) + hangul, pcRow("Malgun Gothic", 700) + hangul, pcRow("Arial", 400)]);
  });

  it("라이선스 줄은 PC 묶음에만 있다", async () => {
    renderPicker();
    await openPicker();
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).not.toBeNull());
    expect(screen.getAllByText(format("I_FONT_LICENSE"))).toHaveLength(1);
    expect(within(group("L_FONT_GROUP_PC")!).getByText(format("I_FONT_LICENSE"))).toBeInTheDocument();
    expect(within(group("L_FONT_GROUP_BUILTIN")!).queryByText(format("I_FONT_LICENSE"))).toBeNull();
    expect(within(group("L_FONT_GROUP_MINE")!).queryByText(format("I_FONT_LICENSE"))).toBeNull();
  });
});

describe("FontPicker 검색 (T20.6)", () => {
  it("세 묶음 모두 이름 일부로 거른다(앞뒤 공백 빼고 대소문자 무시), 빈 내장 묶음은 숨기고 내 폰트 묶음은 비어도 남긴다", async () => {
    renderPicker();
    await openPicker();
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).not.toBeNull());
    const box = screen.getByLabelText(format("L_FONT_SEARCH"));
    await userEvent.type(box, "  aR ");
    expect(rowNames("L_FONT_GROUP_BUILTIN")).toEqual(["Pretendard"]);
    expect(rowNames("L_FONT_GROUP_MINE")).toEqual([]);
    expect(rowNames("L_FONT_GROUP_PC")).toEqual([pcRow("Arial", 400)]);
    await userEvent.clear(box);
    await userEvent.type(box, "BRAND");
    expect(group("L_FONT_GROUP_BUILTIN")).toBeNull();
    expect(rowNames("L_FONT_GROUP_MINE")).toEqual(["BrandSans"]);
    expect(rowNames("L_FONT_GROUP_PC")).toEqual([]);
  });
});

describe("FontPicker PC 목록 다시 읽기 (T20.6)", () => {
  it("열 때마다 listPc 를 다시 부른다", async () => {
    renderPicker();
    await openPicker();
    expect(listPc).toHaveBeenCalledTimes(1);
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    await openPicker();
    expect(listPc).toHaveBeenCalledTimes(2);
  });

  it("새로 고침은 listPc 를 다시 부르고 새 목록을 보인다", async () => {
    renderPicker();
    await openPicker();
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).not.toBeNull());
    listPc.mockResolvedValueOnce([...PC, pcFont("c1", "Verdana", 400, false)]);
    await userEvent.click(screen.getByRole("button", { name: format("L_FONT_REFRESH") }));
    expect(listPc).toHaveBeenCalledTimes(2);
    await waitFor(() => expect(rowNames("L_FONT_GROUP_PC")).toContain(pcRow("Verdana", 400)));
  });

  it("읽는 동안은 앞 목록을 보이고, 끝나면 새 목록으로 바꾼다", async () => {
    renderPicker();
    await openPicker();
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).not.toBeNull());
    await userEvent.keyboard("{Escape}");
    const next = deferred<fonts.PcFont[]>();
    listPc.mockReturnValueOnce(next.promise);
    await openPicker();
    expect(rowNames("L_FONT_GROUP_PC")).toContain(pcRow("Arial", 400));
    expect(group("L_FONT_GROUP_PC")).toHaveAttribute("aria-busy", "true");
    next.resolve([pcFont("c1", "Verdana", 400, false)]);
    await waitFor(() => expect(rowNames("L_FONT_GROUP_PC")).toEqual([pcRow("Verdana", 400)]));
    expect(group("L_FONT_GROUP_PC")).not.toHaveAttribute("aria-busy");
  });

  it("늦게 끝난 앞 요청은 뒤 요청의 목록을 덮지 않는다", async () => {
    const first = deferred<fonts.PcFont[]>();
    const second = deferred<fonts.PcFont[]>();
    listPc.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    renderPicker();
    await openPicker();
    await userEvent.keyboard("{Escape}");
    await openPicker();
    second.resolve([pcFont("c1", "Verdana", 400, false)]);
    await waitFor(() => expect(rowNames("L_FONT_GROUP_PC")).toEqual([pcRow("Verdana", 400)]));
    await act(async () => first.resolve(PC));
    expect(rowNames("L_FONT_GROUP_PC")).toEqual([pcRow("Verdana", 400)]);
    expect(group("L_FONT_GROUP_PC")).not.toHaveAttribute("aria-busy");
  });

  it("listPc 가 실패하면 앞 목록도 버리고 PC 묶음 없이 내장·내 폰트만, 오류창 없음", async () => {
    renderPicker();
    await openPicker();
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).not.toBeNull());
    await userEvent.keyboard("{Escape}");
    listPc.mockRejectedValueOnce({ code: "E_IO", message: "fonts_list_pc E_IO", params: {} });
    await openPicker();
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).toBeNull());
    expect(rowNames("L_FONT_GROUP_BUILTIN")).toEqual(["Pretendard", "Noto Sans KR"]);
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("FontPicker 지금 값 표시 (F20)", () => {
  const show = (value: { family: string; weight: number; pcId?: string }, families: fonts.FontFamily[] | null = FAMILIES) =>
    render(<FontPicker label="title font" value={value} families={families} onChange={vi.fn()} onFontsChanged={vi.fn()} />);

  it("목록에 없는 패밀리면 이름 + (없음)", () => {
    show({ family: "Gone Sans", weight: 400 });
    expect(trigger()).toHaveTextContent(format("L_FONT_MISSING", { name: "Gone Sans" }));
  });

  it("내장·내 폰트에 있으면 이름만", () => {
    show({ family: "BrandSans", weight: 300 });
    expect(trigger().textContent).toBe("BrandSans");
  });

  it("복사 전 PC 값(pcId)·목록을 읽는 중(null)이면 이름만", () => {
    show({ family: "Malgun Gothic", weight: 400, pcId: "a1" });
    expect(trigger().textContent).toBe("Malgun Gothic");
    cleanup();
    show({ family: "Gone Sans", weight: 400 }, null);
    expect(trigger().textContent).toBe("Gone Sans");
  });
});

describe("FontPicker 고르기", () => {
  it("PC 줄을 고르면 pcId 를 함께 넘기고 복사는 하지 않는다", async () => {
    const onChange = renderPicker();
    await openPicker();
    await userEvent.click(await screen.findByRole("button", { name: pcRow("Malgun Gothic", 400) + format("L_FONT_TAG_HANGUL") }));
    expect(onChange).toHaveBeenCalledExactlyOnceWith({ family: "Malgun Gothic", weight: 400, pcId: "a1" });
    expect(fonts.copyPc).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("내장·내 폰트는 지금 굵기가 있으면 유지, 없으면 첫 굵기", async () => {
    const onChange = renderPicker();
    await openPicker();
    await userEvent.click(screen.getByRole("button", { name: "Noto Sans KR" }));
    expect(onChange).toHaveBeenLastCalledWith({ family: "Noto Sans KR", weight: 700 });
    await openPicker();
    await userEvent.click(screen.getByRole("button", { name: "BrandSans" }));
    expect(onChange).toHaveBeenLastCalledWith({ family: "BrandSans", weight: 300 });
  });

  it("키보드: Enter 로 열면 검색 칸, ↓ 로 줄 이동, Enter 로 고르고 단추로 돌아온다", async () => {
    const onChange = renderPicker();
    trigger().focus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByLabelText(format("L_FONT_SEARCH"))).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}{ArrowDown}");
    expect(screen.getByRole("button", { name: "Noto Sans KR" })).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    expect(screen.getByRole("button", { name: "Pretendard" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(onChange).toHaveBeenCalledExactlyOnceWith({ family: "Pretendard", weight: 700 });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(trigger()).toHaveFocus();
  });

  it("키보드: ↑↓ 는 팝업 안 단추 전체(삭제·폰트 파일 추가·새로 고침 포함)를 돈다", async () => {
    renderPicker();
    trigger().focus();
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).not.toBeNull());
    const search = screen.getByLabelText(format("L_FONT_SEARCH"));
    const button = (name: string) => screen.getByRole("button", { name });
    const order = [
      button("Pretendard"),
      button("Noto Sans KR"),
      button("BrandSans"),
      button(format("L_REMOVE_ITEM", { name: "BrandSans 300" })),
      button(format("L_REMOVE_ITEM", { name: "BrandSans 800" })),
      button(format("L_FONT_ADD_FILE")),
      button(format("L_FONT_REFRESH")),
      ...PC.map((p) => button(pcRow(p.family, p.weight) + (p.hangul ? format("L_FONT_TAG_HANGUL") : ""))),
      search,
    ];
    for (const el of order) {
      await userEvent.keyboard("{ArrowDown}");
      expect(el).toHaveFocus();
    }
    await userEvent.keyboard("{ArrowUp}");
    expect(order.at(-2)).toHaveFocus();
  });

  it("내 폰트 업로드가 끝나면 onFontsChanged 를 부른다", async () => {
    vi.mocked(fonts.upload).mockResolvedValue({ status: "saved", family: "BrandSans", weight: 300 });
    const onFontsChanged = vi.fn();
    renderPicker(vi.fn(), onFontsChanged);
    await openPicker();
    await userEvent.upload(screen.getByTestId("fontFile"), new File(["x"], "BrandSans.ttf"));
    await waitFor(() => expect(onFontsChanged).toHaveBeenCalledOnce());
  });

  it("내 폰트 업로드·삭제가 끝나면 PC 목록도 다시 읽는다(겹치는 PC 줄이 빠지게)", async () => {
    vi.mocked(fonts.upload).mockResolvedValue({ status: "saved", family: "Malgun Gothic", weight: 400 });
    vi.mocked(fonts.remove).mockResolvedValue(null);
    renderPicker();
    await openPicker();
    await waitFor(() => expect(group("L_FONT_GROUP_PC")).not.toBeNull());
    listPc.mockResolvedValueOnce(PC.slice(1));
    await userEvent.upload(screen.getByTestId("fontFile"), new File(["x"], "malgun.ttf"));
    await waitFor(() => expect(rowNames("L_FONT_GROUP_PC")).not.toContain(pcRow("Malgun Gothic", 400) + format("L_FONT_TAG_HANGUL")));
    expect(listPc).toHaveBeenCalledTimes(2);
    await userEvent.click(screen.getByRole("button", { name: format("L_REMOVE_ITEM", { name: "BrandSans 300" }) }));
    await userEvent.click(screen.getByRole("button", { name: format("L_REMOVE") }));
    await waitFor(() => expect(listPc).toHaveBeenCalledTimes(3));
  });

  it("disabled 면 눌러도·Enter 로도 열리지 않고 포커스는 단추에 남는다, 열려 있던 팝업은 닫는다", async () => {
    const props = { label: "title font", value: { family: "Pretendard", weight: 700 }, families: FAMILIES, onChange: vi.fn(), onFontsChanged: vi.fn() };
    const { rerender } = render(<FontPicker {...props} />);
    await openPicker();
    rerender(<FontPicker {...props} disabled />);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(trigger()).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(trigger());
    trigger().focus();
    await userEvent.keyboard("{Enter}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(trigger()).toHaveFocus();
    expect(listPc).toHaveBeenCalledTimes(1);
  });

  it("키보드: Esc 는 고르지 않고 닫고 단추로 포커스", async () => {
    const onChange = renderPicker();
    trigger().focus();
    await userEvent.keyboard("{Enter}{ArrowDown}{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(trigger()).toHaveFocus();
    expect(onChange).not.toHaveBeenCalled();
  });
});

describe("popPlace 팝업 자리 (F21 오른쪽 편집 패널 안)", () => {
  const view = { width: 1024, height: 700 };

  it("트리거 왼쪽에 맞추고 아래로 연다", () => {
    expect(popPlace({ left: 100, top: 80, bottom: 112 }, 288, view)).toEqual({ left: "100px", top: "116px", bottom: "auto", maxHeight: "420px" });
  });

  it("창 오른쪽을 넘으면 창 안으로 당긴다(편집 패널 끝 트리거)", () => {
    expect(popPlace({ left: 749, top: 407, bottom: 439 }, 288, view).left).toBe(`${1024 - 8 - 288}px`);
  });

  it("창이 팝업보다 좁으면 왼쪽 가장자리에 붙인다", () => {
    expect(popPlace({ left: 50, top: 0, bottom: 32 }, 288, { width: 280, height: 700 }).left).toBe("8px");
  });

  it("아래가 상한보다 모자라고 위가 더 넓으면 위로 열고 높이를 위 자리로 줄인다", () => {
    expect(popPlace({ left: 100, top: 600, bottom: 632 }, 288, view)).toEqual({ left: "100px", top: "auto", bottom: "104px", maxHeight: "420px" });
    expect(popPlace({ left: 100, top: 400, bottom: 432 }, 288, view)).toMatchObject({ top: "auto", maxHeight: "388px" });
  });

  it("아래가 위보다 넓으면 상한보다 모자라도 아래로 열고 높이를 아래 자리로 줄인다", () => {
    expect(popPlace({ left: 100, top: 250, bottom: 282 }, 288, view)).toEqual({ left: "100px", top: "286px", bottom: "auto", maxHeight: "406px" });
  });
});
