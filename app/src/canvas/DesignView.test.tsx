import { describe, expect, it } from "vitest";
import { render } from "@testing-library/react";
import { ESLint } from "eslint";
import basic from "../../shared/fixtures/design/v1/basic.json";
import mixed from "../../shared/fixtures/layout/mixed_ko_en.json";
import fallback from "../../shared/fixtures/layout/fallback_han_emoji.json";
import type { Design, Element } from "../domain";
import { DesignView, type Layouts, type TextLayout } from ".";

const XML_NS = "http://www.w3.org/XML/1998/namespace";
const urlOf = (key: string) => `popasset://localhost/project/p1/${key}`;

/** basic.json 을 고쳐 쓴다: 제목·가격 문구를 레이아웃 fixture 의 입력으로 바꾸고 로고 자리에 자산을 넣는다. */
function fixtureDesign(): Design {
  const design = structuredClone(basic) as Design;
  const patch: Record<string, Partial<Element>> = {
    a1b2c3d4: { text: mixed.input.content },
    c0ffee01: { text: fallback.input.content },
    "4b5a6978": { src: "aaaa.png" },
  };
  design.elements = design.elements.map((el) => ({ ...el, ...patch[el.id] }) as Element);
  return design;
}

const layouts: Layouts = {
  a1b2c3d4: mixed.layout as TextLayout,
  c0ffee01: fallback.layout as TextLayout,
};

/** 요소 순서(= 겹침 순서)대로의 요소 그룹. */
function groups(design: Design, given: Layouts = layouts) {
  const { container } = render(<DesignView design={design} layouts={given} urlOf={urlOf} label="시안 미리보기" />);
  return [...container.querySelectorAll("svg > g")];
}

describe("DesignView", () => {
  it("캔버스 크기의 viewBox 와 배경, 요소마다 그룹 하나를 그린다", () => {
    const design = fixtureDesign();
    const { container, getByRole } = render(
      <DesignView design={design} layouts={layouts} urlOf={urlOf} label="시안 미리보기" />,
    );
    const svg = getByRole("img", { name: "시안 미리보기" });
    expect(svg).toHaveAttribute("viewBox", "0 0 1080 1920");
    expect(svg.querySelector(":scope > rect")).toHaveAttribute("fill", "#FFFFFF");
    expect(container.querySelectorAll("svg > g")).toHaveLength(design.elements.length);
  });

  it("요소 그룹마다 data-el 에 요소 id 를 단다(겹침 순서 그대로)", () => {
    const design = fixtureDesign();
    expect(groups(design).map((g) => g.getAttribute("data-el"))).toEqual(design.elements.map((el) => el.id));
  });

  it("이미지 aiNote 는 SVG 에 나오지 않는다", () => {
    const note = "AI에 전할 설명 고유문구 7f3a";
    const design = fixtureDesign();
    design.elements = design.elements.map((el) => (el.kind === "image" ? { ...el, aiNote: note } : el)) as unknown as Design["elements"];
    const { container } = render(<DesignView design={design} layouts={layouts} urlOf={urlOf} label="시안 미리보기" />);
    expect(container.innerHTML).not.toContain(note);
    expect(container.innerHTML).not.toContain("7f3a");
  });

  it("상자보다 큰 path 도 d 그대로, clipPath 없이 다 그린다", () => {
    const design = fixtureDesign();
    design.elements = design.elements.map((el) => (el.id === "fedcba98" ? { ...el, w: 10, h: 10 } : el));
    const { container } = render(<DesignView design={design} layouts={layouts} urlOf={urlOf} label="시안 미리보기" />);
    const path = container.querySelector('[data-el="fedcba98"] path');
    expect(path).toHaveAttribute("d", "M0 0 L100 0 L50 100 Z");
    expect(path).toHaveAttribute("transform", "translate(100 1600)");
    expect(container.querySelector("clipPath")).toBeNull();
    expect(container.querySelector("[clip-path]")).toBeNull();
  });

  it("글자 단위 대체 폰트 fixture 의 런을 글꼴·굵기·글자 그대로 tspan 으로 옮긴다", () => {
    const bytes = new TextEncoder().encode(fallback.input.content);
    const expected = fallback.layout.lines.flatMap((line) =>
      line.runs.map((run) => [
        `"${run.font.family}"`,
        String(run.font.weight),
        new TextDecoder().decode(bytes.slice(run.textRange.start, run.textRange.end)),
      ]),
    );
    const spans = [...groups(fixtureDesign())[3].querySelectorAll("tspan")];
    expect(spans.map((s) => [s.getAttribute("font-family"), s.getAttribute("font-weight"), s.textContent])).toEqual(expected);
  });

  it("텍스트는 레이아웃 줄마다 text 하나, 기준선 y·정렬 x 를 요소 위치에 더한다", () => {
    const texts = [...groups(fixtureDesign())[2].querySelectorAll("text")];
    expect(texts.map((t) => t.textContent)).toEqual(["Hello 세계,", "popEditor로", "만든 포스터", "2026년"]);
    expect(texts[0]).toHaveAttribute("x", "90");
    expect(texts[0]).toHaveAttribute("y", String(200 + 22.93));
    expect(texts[3]).toHaveAttribute("y", String(200 + 109.33));
    expect(texts[0]).toHaveAttribute("fill", "#111111");
    expect(texts[0]).toHaveAttribute("font-size", "96");
    expect(texts[0].getAttributeNS(XML_NS, "space")).toBe("preserve");
  });

  it("런마다 tspan 에 그 런의 글꼴을 지정하고 앞 공백을 보존한다", () => {
    const price = groups(fixtureDesign())[3];
    const spans = [...price.querySelectorAll("tspan")];
    expect(spans.map((s) => s.textContent)).toEqual(["漢字", " 테스트 😀"]);
    expect(spans[0]).toHaveAttribute("font-family", '"Noto Sans KR"');
    expect(spans[1]).toHaveAttribute("font-family", '"Pretendard"');
    expect(spans[1]).toHaveAttribute("font-weight", "400");
  });

  it("회전은 상자 중심 기준 rotate, 0 이면 변환이 없다", () => {
    const g = groups(fixtureDesign());
    expect(g[3]).toHaveAttribute("transform", "rotate(12.5 230 1450)");
    expect(g[6]).toHaveAttribute("transform", "rotate(45.25 540 345)");
    expect(g[2]).not.toHaveAttribute("transform");
  });

  it("이미지는 cover=slice, contain=meet, fill=none 이고 src 는 urlOf 결과다", () => {
    const design = fixtureDesign();
    design.elements = [...design.elements, { ...design.elements[0], id: "11112222", fit: "fill" } as Element];
    const g = groups(design);
    const product = g[0].querySelector("image");
    expect(product).toHaveAttribute("href", urlOf((design.elements[0] as { src: string }).src));
    expect(product).toHaveAttribute("preserveAspectRatio", "xMidYMid slice");
    expect(product).toHaveAttribute("width", "1080");
    expect(g[1].querySelector("image")).toHaveAttribute("preserveAspectRatio", "xMidYMid meet");
    expect(g[8].querySelector("image")).toHaveAttribute("preserveAspectRatio", "none");
  });

  it("빈 이미지 자리(src null)와 레이아웃이 아직 없는 텍스트는 그리지 않는다", () => {
    const g = groups(structuredClone(basic) as Design, {});
    expect(g[1].querySelector("image")).toBeNull();
    expect(g[2].querySelector("text")).toBeNull();
  });

  it("placeholders 면 빈 이미지 자리를 요소 상자의 자리 표시 rect 로 그리고, 자산이 있는 이미지는 그대로다", () => {
    const { container } = render(
      <DesignView design={structuredClone(basic) as Design} layouts={{}} urlOf={urlOf} label="템플릿" placeholders />,
    );
    const g = [...container.querySelectorAll("svg > g")];
    const slot = g[1].querySelector("rect");
    expect([slot?.getAttribute("x"), slot?.getAttribute("y"), slot?.getAttribute("width"), slot?.getAttribute("height")]).toEqual(["40", "40", "200", "80"]);
    expect(g[1].querySelector("image")).toBeNull();
    expect(g[0].querySelector("image")).not.toBeNull();
    expect(g[0].querySelector("rect")).toBeNull();
  });

  it("도형은 rect·ellipse·line·path 로, 채움·선이 없으면 none", () => {
    const g = groups(fixtureDesign());
    const rect = g[4].querySelector("rect");
    expect(rect).toHaveAttribute("fill", "#E60012");
    expect(rect).toHaveAttribute("stroke", "none");
    expect(rect).toHaveAttribute("rx", "0");
    const ellipse = g[5].querySelector("ellipse");
    expect(ellipse).toHaveAttribute("cx", "880");
    expect(ellipse).toHaveAttribute("ry", "80");
    expect(ellipse).toHaveAttribute("fill", "none");
    expect(ellipse).toHaveAttribute("stroke-width", "4");
    const line = g[6].querySelector("line");
    expect([line?.getAttribute("x1"), line?.getAttribute("y1"), line?.getAttribute("x2")]).toEqual(["90", "345", "990"]);
    const path = g[7].querySelector("path");
    expect(path).toHaveAttribute("d", "M0 0 L100 0 L50 100 Z");
    expect(path).toHaveAttribute("transform", "translate(100 1600)");
  });
});

describe("canvas 의존 규칙(eslint)", { timeout: 30000 }, () => {
  const lint = async (code: string) => {
    const [result] = await new ESLint().lintText(code, { filePath: "src/canvas/probe.ts" });
    return result.messages.map((m) => m.ruleId);
  };

  it("canvas 가 ipc·@tauri-apps 를 import 하면 막는다", async () => {
    expect(await lint('import { fonts } from "../ipc";\nexport const f = fonts;\n')).toContain("no-restricted-imports");
    expect(await lint('import { invoke } from "@tauri-apps/api/core";\nexport const i = invoke;\n')).toContain(
      "no-restricted-imports",
    );
  });

  it("canvas 가 domain 을 import 하는 것은 허용한다", async () => {
    expect(await lint('import { limits } from "../domain";\nexport const l = limits;\n')).toEqual([]);
  });
});
