import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { LayoutDeps } from "../../canvas";
import type { Design } from "../../domain";
import type { TemplateItem, Variant } from "../../ipc";
import { setLanguage } from "../../ui/messages";
import { TemplateGallery } from "./TemplateGallery";
import { VariantCard } from "./VariantCard";

const PORTRAIT = basic as Design;
const LANDSCAPE: Design = { ...PORTRAIT, canvas: { ...PORTRAIT.canvas, w: 1920, h: 1080 } };
const KINDS = ["sale", "new", "event", "floor", "brand"];
// 백엔드 기본 템플릿 이름은 문구 키(builtin.json, F14).
const builtin = (o: "portrait" | "landscape"): TemplateItem[] =>
  KINDS.map((id) => ({
    id: `builtin-${id}-${o}`,
    name: `L_TPL_BUILTIN_${id.toUpperCase()}_${o.toUpperCase()}`,
    orientation: o,
    builtin: true,
    design: o === "portrait" ? PORTRAIT : LANDSCAPE,
  }));
const BUILTIN = [...builtin("portrait"), ...builtin("landscape")];
const MINE: TemplateItem = { id: "0123456789abcdef", name: "봄세일 세로 v2", orientation: "portrait", builtin: false, design: PORTRAIT };

// 레이아웃은 오지 않는 채로 둔다(글자 없이 도형·자리 표시만 그려짐).
const layout: LayoutDeps = { fetch: () => new Promise(() => {}), fontUrlOf: () => "", fontVersion: 0 };

type Props = Partial<Parameters<typeof TemplateGallery>[0]>;
function show(props: Props = {}) {
  const onSelect = vi.fn();
  const view = render(
    <TemplateGallery templates={[...BUILTIN, MINE]} presetOrientation="portrait" selectedId={null} onSelect={onSelect} layout={layout} {...props} />,
  );
  return { onSelect, ...view };
}
const headings = () => screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent);
const groupOf = (title: string) => screen.getAllByRole("heading", { level: 3 }).find((h) => h.textContent === title)!.parentElement!;
const DIFF = " (프리셋과 방향 다름)";
const LANDSCAPE_DIFF = `기본 템플릿, 가로${DIFF}`;

describe("TemplateGallery 묶음", () => {
  it("기본 10종을 세로·가로 묶음으로, 내 템플릿을 따로 묶고 썸네일을 그린다(T4.1)", () => {
    show();
    expect(headings()).toEqual(["기본 템플릿, 세로", LANDSCAPE_DIFF, "내 템플릿, 세로"]);
    const names = (title: string) => within(groupOf(title)).getAllByRole("button").map((b) => b.getAttribute("aria-label"));
    expect(names("기본 템플릿, 세로")).toEqual(["세일 세로", "신상품 세로", "이벤트 세로", "층별안내 세로", "브랜드소개 세로"]);
    expect(names(LANDSCAPE_DIFF)).toEqual(["세일 가로", "신상품 가로", "이벤트 가로", "층별안내 가로", "브랜드소개 가로"]);
    expect(names("내 템플릿, 세로")).toEqual(["봄세일 세로 v2"]);
    expect(within(screen.getByTestId("tpls")).getAllByRole("img")).toHaveLength(11);
  });

  it("썸네일은 빈 이미지 자리를 자리 표시 상자로 그린다", () => {
    show({ templates: [MINE] });
    const svg = within(groupOf("내 템플릿, 세로")).getByRole("img", { name: "봄세일 세로 v2" });
    expect(svg).toHaveAttribute("viewBox", "0 0 1080 1920");
    const logoSlot = svg.querySelectorAll(":scope > g")[1];
    expect(logoSlot.querySelector("rect")).toHaveAttribute("width", "200");
  });

  it("내 템플릿이 없으면 묶음 제목과 저장 안내를 보인다", () => {
    show({ templates: BUILTIN });
    expect(headings()).toEqual(["기본 템플릿, 세로", LANDSCAPE_DIFF, "내 템플릿"]);
    expect(within(groupOf("내 템플릿")).getByText("저장한 템플릿이 없습니다.")).toBeInTheDocument();
    expect(within(groupOf("내 템플릿")).getByText("편집 화면에서 시안을 내 템플릿으로 저장할 수 있습니다.")).toBeInTheDocument();
  });
});

describe("TemplateGallery 방향 다름(T4.4)", () => {
  it("가로 프리셋이면 세로 묶음(기본·내)에만 표시한다", () => {
    show({ presetOrientation: "landscape" });
    expect(headings()).toEqual([`기본 템플릿, 세로${DIFF}`, "기본 템플릿, 가로", `내 템플릿, 세로${DIFF}`]);
  });

  it("세로 프리셋이면 가로 묶음에만 표시한다", () => {
    show();
    expect(screen.getAllByText(DIFF.trim(), { exact: false })).toHaveLength(1);
    expect(groupOf(LANDSCAPE_DIFF)).toBeInTheDocument();
  });

  it("정사각 프리셋·프리셋 없음이면 표시하지 않는다", () => {
    const { rerender, onSelect } = show({ presetOrientation: "square" });
    expect(screen.queryByText(DIFF.trim(), { exact: false })).toBeNull();
    rerender(<TemplateGallery templates={[...BUILTIN, MINE]} presetOrientation={null} selectedId={null} onSelect={onSelect} layout={layout} />);
    expect(screen.queryByText(DIFF.trim(), { exact: false })).toBeNull();
  });
});

describe("TemplateGallery 선택", () => {
  it("템플릿을 누르면 그 id 로 onSelect 를 부른다", async () => {
    const { onSelect } = show();
    await userEvent.click(screen.getByRole("button", { name: "신상품 가로" }));
    expect(onSelect).toHaveBeenCalledWith("builtin-new-landscape");
  });

  it("고른 템플릿은 눌린 상태, 자동 선택은 꺼지고 안내에 이름이 나온다", () => {
    show({ selectedId: MINE.id });
    expect(screen.getByRole("button", { name: MINE.name })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "세일 세로" })).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId("autoT")).not.toBeChecked();
    expect(screen.getByTestId("tplNote")).toHaveTextContent("직접 고른 봄세일 세로 v2 템플릿을 사용합니다.");
  });

  it("자동 선택이 기본이고, 켜면 null·끄면 프리셋 방향의 첫 템플릿으로 onSelect 를 부른다", async () => {
    const { onSelect, rerender } = show({ presetOrientation: "landscape" });
    expect(screen.getByRole("checkbox", { name: "프롬프트로 자동 선택" })).toBeChecked();
    expect(screen.getByTestId("tplNote")).toHaveTextContent("프롬프트에 맞춰 프리셋 방향의 템플릿을 고릅니다.");
    await userEvent.click(screen.getByTestId("autoT"));
    expect(onSelect).toHaveBeenLastCalledWith("builtin-sale-landscape");
    rerender(<TemplateGallery templates={[...BUILTIN, MINE]} presetOrientation="landscape" selectedId="builtin-sale-landscape" onSelect={onSelect} layout={layout} />);
    await userEvent.click(screen.getByTestId("autoT"));
    expect(onSelect).toHaveBeenLastCalledWith(null);
  });
});

describe("기본 템플릿 이름 = 문구 키(F14)", () => {
  const card = (templateId: string, templateName: string) => {
    const v: Variant = { design: PORTRAIT, templateId, templateName, warnings: [], imageAsText: false };
    const { container } = render(
      <VariantCard variant={v} index={0} provider="Claude" urlOf={() => ""} layout={layout} picked={false} onPick={vi.fn()} onEdit={vi.fn()} />,
    );
    return within(container).getByTestId("variant");
  };

  it("en 이면 기본 템플릿 이름·고른 안내를 영어로, 내 템플릿 이름은 그대로 보인다", () => {
    setLanguage("en");
    show({ selectedId: "builtin-new-landscape" });
    const names = within(screen.getByTestId("tpls")).getAllByRole("button").map((b) => b.getAttribute("aria-label"));
    expect(names.slice(0, 2)).toEqual(["Sale (portrait)", "New arrivals (portrait)"]);
    expect(names.at(-1)).toBe(MINE.name);
    expect(screen.getByRole("button", { name: "New arrivals (landscape)" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId("tplNote")).toHaveTextContent("Uses the chosen template: New arrivals (landscape).");
  });

  it("시안 카드의 템플릿 이름: 기본은 그 언어 문구, 내 템플릿은 사용자 글 그대로", () => {
    expect(card("builtin-sale-portrait", "L_TPL_BUILTIN_SALE_PORTRAIT")).toHaveTextContent("템플릿: 세일 세로");
    setLanguage("en");
    expect(card("builtin-sale-landscape", "L_TPL_BUILTIN_SALE_LANDSCAPE")).toHaveTextContent("Template: Sale (landscape)");
    expect(card(MINE.id, "L_TPL_BUILTIN_SALE_PORTRAIT")).toHaveTextContent("Template: L_TPL_BUILTIN_SALE_PORTRAIT");
  });
});
