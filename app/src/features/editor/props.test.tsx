import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Layouts } from "../../canvas";
import type { Design, Element } from "../../domain";
import type { fonts } from "../../ipc";
import { editorReducer, initEditor } from "./editorState";
import type { FieldValue } from "./fieldRules";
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

function renderPanel(element: Element | null, layouts: Layouts = {}) {
  const onChange = vi.fn<(v: FieldValue) => void>();
  render(<PropsPanel element={element} families={FAMILIES} layouts={layouts} onChange={onChange} />);
  return onChange;
}

const box = (name: string) => screen.getByLabelText<HTMLInputElement>(name);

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
    expect(box("폰트").value).toBe("Pretendard");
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
    await user.selectOptions(box("폰트"), "Noto Sans KR");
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

  it("굵기 목록 = 폰트 목록의 그 패밀리 굵기", () => {
    renderPanel(TITLE);
    const opts = within(box("굵기")).getAllByRole("option").map((o) => o.textContent);
    expect(opts).toEqual(["400", "600", "700"]);
    const fams = within(box("폰트")).getAllByRole("option").map((o) => o.textContent);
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
    await user.click(box("AI에 전할 설명"));
    await user.paste("나".repeat(301));
    await user.tab();
    expect(screen.getByRole("alert")).toHaveTextContent("E_RANGE: AI에 전할 설명은(는) 0~300 사이여야 합니다");
    expect(box("AI에 전할 설명").value).toBe("");
    expect(onChange).not.toHaveBeenCalled();
    await user.click(box("AI에 전할 설명"));
    await user.paste("나".repeat(300));
    await user.tab();
    expect(onChange).toHaveBeenCalledWith({ field: "aiNote", value: "나".repeat(300) });
  });

  it("텍스트·도형엔 설명 칸 없음", () => {
    renderPanel(TITLE);
    expect(screen.queryByLabelText("AI에 전할 설명")).toBeNull();
  });

  it("도형 색은 fill, 빈 칸 = 채움 없음", async () => {
    const onChange = renderPanel(RECT);
    expect(box("색").value).toBe("#E60012");
    expect(screen.queryByLabelText("AI에 전할 설명")).toBeNull();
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
